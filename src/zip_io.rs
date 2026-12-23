use super::{Job, Pack, validate_name};
use anyhow::{Context, Result, ensure};
use std::{
    fs::{self, File},
    io::{BufWriter, Read, Write},
    os::windows::fs::MetadataExt,
    path::Path,
    sync::atomic::Ordering,
};
use windows_sys::Win32::{
    Foundation::FILETIME, Storage::FileSystem::FileTimeToLocalFileTime,
    System::WindowsProgramming::FileTimeToDosDateTime,
};
use zip::{AesMode, CompressionMethod, DateTime, ZipWriter, write::SimpleFileOptions};

fn modified(meta: &fs::Metadata) -> DateTime {
    let t = meta.last_write_time();
    let stamp = FILETIME {
        dwLowDateTime: t as u32,
        dwHighDateTime: (t >> 32) as u32,
    };
    let mut local = FILETIME::default();
    let (mut date, mut time) = (0, 0);
    unsafe {
        if FileTimeToLocalFileTime(&stamp, &mut local) != 0
            && FileTimeToDosDateTime(&local, &mut date, &mut time) != 0
        {
            return DateTime::try_from((date, time)).unwrap_or_default();
        }
    }
    DateTime::default()
}

// ZIP AES uses UTF-8 password bytes, including for non-ASCII passphrases.
pub(super) fn write_zip(job: &Job<'_>, p: &Pack, dest: &Path) -> Result<()> {
    ensure!(
        !job.password.contains(['\r', '\n', '\0']) && job.password.len() <= 512,
        "密码格式无效"
    );
    let mut pending = Vec::new();
    for input in &p.inputs {
        pending.push((input.clone(), input.parent().context("源路径无效")?));
    }
    let mut entries = Vec::new();
    let mut total = 0u64;
    while let Some((path, root)) = pending.pop() {
        ensure!(!job.stop.load(Ordering::Relaxed), "操作已取消");
        let meta = path.symlink_metadata()?;
        ensure!(
            meta.file_attributes() & 0x400 == 0,
            "不能压缩链接或重解析点：{}",
            path.display()
        );
        let name = path
            .strip_prefix(root)?
            .to_str()
            .context("文件名编码无效")?
            .replace('\\', "/");
        validate_name(&name)?;
        if meta.is_dir() {
            for e in fs::read_dir(&path)? {
                pending.push((e?.path(), root));
            }
        } else {
            total += meta.len();
        }
        entries.push((path, name, meta));
    }
    let mut writer = ZipWriter::new(BufWriter::new(File::create_new(dest)?));
    let mut opts = SimpleFileOptions::default()
        .compression_method(if p.method == "ZSTD" {
            CompressionMethod::Zstd
        } else {
            CompressionMethod::Deflated
        })
        .compression_level(Some(p.level.into()));
    if !job.password.is_empty() {
        opts = opts.with_aes_encryption(AesMode::Aes256, job.password);
    }
    let mut buf = vec![0; 256 * 1024];
    let (mut done, mut last) = (0u64, 0);
    for (path, name, meta) in entries {
        ensure!(!job.stop.load(Ordering::Relaxed), "操作已取消");
        let options = opts.last_modified_time(modified(&meta));
        if meta.is_dir() {
            writer.add_directory(name, options)?;
            continue;
        }
        let mut src = File::open(&path).with_context(|| format!("无法打开 {}", path.display()))?;
        writer.start_file(name, options.large_file(meta.len() >= 4_000_000_000))?;
        loop {
            ensure!(!job.stop.load(Ordering::Relaxed), "操作已取消");
            let n = src.read(&mut buf)?;
            if n == 0 {
                break;
            }
            writer.write_all(&buf[..n])?;
            done += n as u64;
            let percent = (done.saturating_mul(100) / total.max(1)).min(99) as u8;
            if percent != last {
                (job.progress)(percent);
                last = percent;
            }
        }
    }
    writer.finish()?.flush()?;
    ensure!(!job.stop.load(Ordering::Relaxed), "操作已取消");
    Ok(())
}
pub(super) fn is_zip(file: &Path) -> bool {
    file.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
}
pub(super) fn read_item(job: &Job<'_>, file: &Path, name: &str) -> Result<Vec<u8>> {
    let mut archive = zip::ZipArchive::new(File::open(file)?)?;
    let mut src = archive
        .by_name_decrypt(name, job.password.as_bytes())
        .context("无法读取文件，请检查密码")?;
    let mut buf = Vec::new();
    transfer(job, &mut src, &mut buf, super::LIMIT as u64)?;
    Ok(buf)
}
fn transfer(job: &Job<'_>, mut src: impl Read, mut dest: impl Write, limit: u64) -> Result<()> {
    let mut buf = vec![0; 128 * 1024];
    let mut count = 0;
    loop {
        ensure!(!job.stop.load(Ordering::Relaxed), "操作已取消");
        let n = src
            .read(&mut buf)
            .context("读取失败，请检查密码或文件完整性")?;
        if n == 0 {
            break;
        }
        count += n as u64;
        ensure!(count <= limit, "文件超出允许的大小");
        dest.write_all(&buf[..n])?;
    }
    Ok(())
}
pub(super) fn extract_utf8(
    job: &Job<'_>,
    file: &Path,
    dest: &Path,
    items: &[String],
) -> Result<()> {
    let mut archive = zip::ZipArchive::new(File::open(file)?)?;
    let selected = items
        .iter()
        .map(String::as_str)
        .collect::<std::collections::HashSet<_>>();
    let len = archive.len();
    for i in 0..len {
        ensure!(!job.stop.load(Ordering::Relaxed), "操作已取消");
        let raw = archive.by_index_raw(i)?;
        let name = raw.name()?.replace('\\', "/");
        let name = name.strip_suffix('/').unwrap_or(&name);
        validate_name(name)?;
        ensure!(!raw.is_symlink(), "不支持链接");
        if !items.is_empty()
            && !selected.contains(name)
            && !name
                .match_indices('/')
                .any(|(i, _)| selected.contains(&name[..i]))
        {
            continue;
        }
        let path = dest.join(name);
        if raw.is_dir() {
            fs::create_dir_all(path)?;
        } else {
            let size = raw.size();
            drop(raw);
            let src = archive
                .by_index_decrypt(i, job.password.as_bytes())
                .map_err(|error| match error {
                    zip::result::ZipError::InvalidPassword => {
                        anyhow::Error::new(super::PasswordRequired)
                    }
                    other => anyhow::Error::new(other),
                })?;
            fs::create_dir_all(path.parent().context("无效路径")?)?;
            transfer(job, src, File::create_new(path)?, size)?;
        }
        (job.progress)(((i + 1) * 100 / len) as u8);
    }
    Ok(())
}
