use anyhow::{Context, Result, bail, ensure};

use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeSet, HashSet},
    fs,
    io::{Cursor, Read, Write},
    os::windows::{ffi::OsStrExt, fs::MetadataExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Duration,
};
use windows_sys::Win32::Storage::FileSystem::MoveFileW;

#[path = "nested.rs"]
mod nested;
#[path = "volumes.rs"]
mod volumes;
#[path = "zip_io.rs"]
mod zip_io;
use crate::components::{
    Part::{self, Extended, Standard},
    engine,
};
pub use crate::formats::EXT;
pub use volumes::distinct;
use volumes::{Pinned, Source};
fn reader(file: &Path) -> Part {
    if file
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("rar"))
    {
        Standard
    } else {
        Extended
    }
}
pub fn ready() -> bool {
    engine(Standard).is_ok() && engine(Extended).is_ok()
}

#[derive(Debug, Serialize, Clone)]
pub struct Entry {
    pub path: String,
    pub size: u64,
    pub dir: bool,
    pub modified: String,
    pub method: String,
    pub encrypted: bool,
}
#[derive(Deserialize)]
pub struct Pack {
    pub inputs: Vec<PathBuf>,
    pub output: PathBuf,
    pub format: String,
    pub method: String,
    pub level: u8,
    pub hide: bool,
}
#[derive(Debug)]
pub struct PasswordRequired;
impl std::fmt::Display for PasswordRequired {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("需要密码或密码不正确，请重新输入")
    }
}
impl std::error::Error for PasswordRequired {}

pub struct Job<'a> {
    pub stop: &'a AtomicBool,
    pub progress: &'a (dyn Fn(u8) + Sync),
    pub password: &'a str,
}
const LIMIT: usize = 64 * 1024 * 1024;

fn read_output(mut pipe: impl Read, overflow: &AtomicBool) -> std::io::Result<Vec<u8>> {
    let mut data = Vec::new();
    pipe.by_ref()
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut data)?;
    if data.len() > LIMIT {
        overflow.store(true, Ordering::Relaxed);
    }
    Ok(data)
}
fn read_messages(mut pipe: impl Read, progress: &(dyn Fn(u8) + Sync)) -> std::io::Result<String> {
    let mut error = Vec::new();
    let mut buf = [0; 4096];
    let mut last = 255;
    let mut digits = 0u16;
    let mut has_digits = false;
    loop {
        let count = pipe.read(&mut buf)?;
        if count == 0 {
            break;
        }
        for &b in &buf[..count] {
            if b == b'%' && has_digits && digits <= 100 && digits as u8 != last {
                last = digits as u8;
                progress(last);
            }
            has_digits = b.is_ascii_digit();
            digits = if has_digits {
                (digits.min(101)) * 10 + (b - b'0') as u16
            } else {
                0
            };
        }
        if error.len() < 32768 {
            error.extend_from_slice(&buf[..count]);
        }
    }
    Ok(String::from_utf8_lossy(&error).trim().to_string())
}

fn validate_name(name: &str) -> Result<()> {
    for part in name.split(['\\', '/']) {
        let base = part
            .split('.')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_uppercase();
        ensure!(
            !part.is_empty()
                && !part.ends_with([' ', '.'])
                && !part.contains([':', '*', '?', '"', '|', '<', '>'])
                && !part.chars().any(char::is_control)
                && !matches!(
                    base.as_str(),
                    "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
                )
                && !((base.starts_with("COM") || base.starts_with("LPT"))
                    && base.len() == 4
                    && base.ends_with(|c: char| c.is_ascii_digit())),
            "压缩包中包含不可安全写入的路径：{name}"
        );
    }
    Ok(())
}
fn parse(s: &str) -> Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for block in s.replace("\r\n", "\n").split("\n\n") {
        let mut lines = block.lines().skip_while(|l| !l.starts_with("Path = "));
        let Some(path) = lines.next().and_then(|l| l.strip_prefix("Path = ")) else {
            continue;
        };
        let fields: Vec<_> = lines.filter_map(|l| l.split_once(" = ")).collect();
        let get = |key: &str| {
            fields
                .iter()
                .find(|v| v.0 == key)
                .map(|v| v.1)
                .unwrap_or("")
        };
        let attrs = get("Attributes");
        ensure!(
            get("Symbolic Link").is_empty()
                && get("Hard Link").is_empty()
                && get("Alternate Stream") != "+"
                && !attrs.contains(" l")
                && !attrs.starts_with('l'),
            "暂不支持包含链接或数据流的压缩包：{path}"
        );
        let path = path.replace('\\', "/");
        validate_name(&path)?;
        entries.push(Entry {
            path,
            size: get("Size").parse().unwrap_or(0),
            dir: get("Folder") == "+" || attrs.starts_with('D') || attrs.contains(" d"),
            modified: get("Modified").chars().take(16).collect(),
            method: get("Method").to_owned(),
            encrypted: get("Encrypted") == "+",
        });
    }
    Ok(entries)
}

fn verify_tree(dir: &Path, sizes: &mut Vec<u64>) -> Result<()> {
    for child in fs::read_dir(dir)? {
        let path = child?.path();
        let meta = path.symlink_metadata()?;
        ensure!(
            meta.file_attributes() & 0x400 == 0,
            "解压结果包含链接，已停止"
        );
        if meta.is_dir() {
            verify_tree(&path, sizes)?;
        } else {
            sizes.push(meta.len());
        }
    }
    Ok(())
}
fn move_new(from: &Path, to: &Path) -> std::io::Result<()> {
    let wide = |path: &Path| {
        path.as_os_str()
            .encode_wide()
            .chain([0])
            .collect::<Vec<_>>()
    };
    // MoveFileW never replaces an existing target, including one created during the job.
    if unsafe { MoveFileW(wide(from).as_ptr(), wide(to).as_ptr()) } == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}
fn unique_move(src: &Path, dest: &Path) -> Result<PathBuf> {
    let mut target = dest.to_owned();
    for i in 2..10002 {
        match move_new(src, &target) {
            Ok(()) => return Ok(target),
            Err(err) if !target.exists() => return Err(err.into()),
            _ => {}
        }
        let (stem, ext) = if src.is_dir() {
            (dest.file_name(), String::new())
        } else {
            (
                dest.file_stem(),
                dest.extension()
                    .map(|e| format!(".{}", e.to_string_lossy()))
                    .unwrap_or_default(),
            )
        };
        target = dest.with_file_name(format!(
            "{} ({i}){ext}",
            stem.context("目标名无效")?.to_string_lossy()
        ));
    }
    bail!("目录中重名文件过多")
}
impl Job<'_> {
    fn cmd(&self, verb: &str, part: Part) -> Result<Command> {
        let mut c = Command::new(engine(part)?);
        c.creation_flags(0x08000000).args([
            verb,
            "-sccUTF-8",
            "-scsUTF-8",
            "-spd",
            "-bse2",
            "-bsp2",
        ]);
        Ok(c)
    }
    fn run(&self, cmd: &mut Command) -> Result<Vec<u8>> {
        ensure!(!self.stop.load(Ordering::Relaxed), "操作已取消");
        ensure!(
            !self.password.contains(['\r', '\n', '\0']) && self.password.len() <= 512,
            "密码格式无效"
        );
        let mut child = cmd
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .stdin(Stdio::piped())
            .spawn()
            .context("无法启动压缩引擎")?;
        if let Some(mut pipe) = child.stdin.take() {
            let _ = writeln!(pipe, "{}", self.password);
        }
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();
        let overflow = AtomicBool::new(false);
        thread::scope(|scope| -> Result<_> {
            let output = scope.spawn(|| read_output(stdout, &overflow));
            let errors = scope.spawn(|| read_messages(stderr, self.progress));
            let status = loop {
                if self.stop.load(Ordering::Relaxed) || overflow.load(Ordering::Relaxed) {
                    let _ = child.kill();
                    let _ = child.wait();
                    bail!(if overflow.load(Ordering::Relaxed) {
                        "列表或预览超过 64 MiB 限制"
                    } else {
                        "操作已取消"
                    });
                }
                if let Some(s) = child.try_wait()? {
                    break s;
                }
                thread::sleep(Duration::from_millis(35));
            };
            let err = errors
                .join()
                .map_err(|_| anyhow::anyhow!("无法读取错误信息"))??;
            let bytes = output
                .join()
                .map_err(|_| anyhow::anyhow!("无法读取结果"))??;
            ensure!(bytes.len() <= LIMIT, "列表或预览超过 64 MiB 限制");
            if !status.success() {
                // The engine echoes file paths in diagnostics. A name containing
                // "password" or "密码" is not evidence that the file is encrypted.
                let message = err.to_lowercase();
                if message.contains("wrong password")
                    || message.contains("incorrect password")
                    || message.contains("password is incorrect")
                    || message.contains("密码错误")
                    || message.contains("密码不正确")
                {
                    bail!(PasswordRequired);
                }
                let reason = match status.code() {
                    Some(1) => "部分文件无法读取，请检查文件占用和访问权限",
                    Some(7) => "当前引擎不支持所选选项或路径，请检查压缩设置",
                    Some(8) => "可用内存不足",
                    _ if err.contains("CRC") => "文件校验失败，压缩包可能已损坏",
                    _ => "请检查压缩格式、文件完整性和目标位置权限",
                };
                bail!("操作失败（{}）。{reason}", status.code().unwrap_or(-1));
            }
            Ok(bytes)
        })
    }
    pub fn list(&self, file: &Path) -> Result<Vec<Entry>> {
        Ok(self.inspect(&Source::new(file))?.0)
    }
    pub fn first_volume(file: &Path) -> PathBuf {
        Source::new(file).first
    }
    fn inspect(&self, source: &Source) -> Result<(Vec<Entry>, String)> {
        source.check()?;
        let file = &source.first;
        let out = self
            .run(self.cmd("l", reader(file))?.args(["-slt", "--"]).arg(file))
            .map_err(|e| {
                if source.split()
                    && !e.to_string().contains("密码")
                    && !self.stop.load(Ordering::Relaxed)
                {
                    e.context("无法读取分卷，请检查是否缺卷、损坏或未放在同一文件夹")
                } else {
                    e
                }
            })?;
        let data = std::str::from_utf8(&out)?.replace("\r\n", "\n");
        let (header, listing) = data
            .split_once("\n----------\n")
            .context("无法识别压缩包目录")?;
        source.count(header)?;
        // A single compressed stream may have no stored path. Its extraction name
        // is derived from the archive name by the command-line engine.
        if !listing.lines().any(|line| line.starts_with("Path = "))
            && listing.lines().any(|line| line.starts_with("Size = "))
            && file.extension().is_some_and(|ext| {
                ["bz2", "xz", "zst", "gz"]
                    .iter()
                    .any(|e| ext.eq_ignore_ascii_case(e))
            })
        {
            let name = file
                .file_stem()
                .and_then(|s| s.to_str())
                .context("压缩包名称无效")?;
            validate_name(name)?;
            return Ok((
                parse(&format!("Path = {name}\n{listing}"))?,
                header.to_owned(),
            ));
        }
        Ok((parse(listing)?, header.to_owned()))
    }
    fn read_item(&self, file: &Path, item: &str) -> Result<Vec<u8>> {
        validate_name(item)?;
        let first = Self::first_volume(file);
        let file = first.as_path();
        if zip_io::is_zip(file) {
            match zip_io::read_item(self, file, item) {
                Ok(bytes) => return Ok(bytes),
                Err(err) if !self.password.is_ascii() => return Err(err),
                _ => {} // Use the companion codec for legacy ZIP methods and name encodings.
            }
        }
        self.run(
            self.cmd("x", reader(file))?
                .args(["-so", "-y", "--"])
                .arg(file)
                .arg(item.replace('/', "\\")),
        )
    }
    pub fn text_preview(&self, file: &Path, item: &str) -> Result<(String, &'static str)> {
        let bytes = self.read_item(file, item)?;
        if let Some((part, kind)) = crate::document::document_kind(item) {
            let mut tmp = tempfile::Builder::new().suffix(".zip").tempfile()?;
            tmp.write_all(&bytes)?;
            let path = tmp.into_temp_path();
            let doc = self.read_item(&path, part)?;
            return Ok((crate::document::paragraphs(&doc, kind)?, kind));
        }
        crate::document::decode(&bytes)
    }
    pub fn preview(&self, file: &Path, item: &str) -> Result<(image::DynamicImage, u32, u32)> {
        self.image(file, item, 2304)
    }
    pub fn thumbnail(&self, file: &Path, item: &str) -> Result<image::DynamicImage> {
        Ok(self.image(file, item, 384)?.0)
    }
    fn image(&self, file: &Path, item: &str, edge: u32) -> Result<(image::DynamicImage, u32, u32)> {
        let bytes = self.read_item(file, item)?;
        ensure!(!self.stop.load(Ordering::Relaxed), "操作已取消");
        let mut reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(16384);
        limits.max_image_height = Some(16384);
        limits.max_alloc = Some(256 * 1024 * 1024);
        reader.limits(limits);
        let mut img = reader.decode().context("无法解码图片，或图片尺寸过大")?;
        let (w, h) = (img.width(), img.height());
        if w.max(h) > edge {
            img = img.thumbnail(edge, edge);
        }
        Ok((img, w, h))
    }
    pub fn smart_command(&self, file: &Path, delete: bool) -> Result<PathBuf> {
        ensure!(!file.as_os_str().is_empty(), "未指定压缩包");
        self.smart(&std::path::absolute(file)?, None, delete)
    }
    pub fn extract(&self, file: &Path, folder: Option<&Path>, items: &[String]) -> Result<PathBuf> {
        self.extract_to(file, folder, items, folder.is_none(), false)
    }
    pub fn smart(&self, file: &Path, folder: Option<&Path>, delete: bool) -> Result<PathBuf> {
        ensure!(
            !delete || folder.is_none(),
            "自动删除仅支持就地智能解压整个压缩包"
        );
        self.extract_to(file, folder, &[], true, delete)
    }
    fn extract_to(
        &self,
        file: &Path,
        folder: Option<&Path>,
        items: &[String],
        smart: bool,
        delete: bool,
    ) -> Result<PathBuf> {
        let source = Source::new(file);
        let first = if delete {
            ensure!(items.is_empty() && smart, "仅整包智能解压可以自动删除");
            source.check()?;
            Some(Pinned::open(source.first.clone()).context("无法锁定压缩包，原文件已保留")?)
        } else {
            None
        };
        let (entries, header) = self.inspect(&source)?;
        ensure!(!entries.is_empty(), "压缩包为空");
        let file = source.first.as_path();
        let pinned = first.map(|f| source.pin(f, &header)).transpose()?;
        let dest = folder.or(file.parent()).context("无效的目标目录")?;
        ensure!(dest.is_dir(), "目标文件夹不存在");
        let staging = tempfile::Builder::new()
            .prefix(".glasszip-")
            .tempdir_in(dest)?;
        let mut cmd = self.cmd("x", reader(file))?;
        cmd.args(["-y", "-aou", "-snl-", "-sns-", "-bso0"])
            .arg(format!("-o{}", staging.path().display()));
        // A sorted index also covers implicit parent directories in ZIP archives.
        // Keep the selection outside the staging tree and the Windows command line.
        let mut selection = None;
        if !items.is_empty() {
            let names = entries
                .iter()
                .map(|e| e.path.as_str())
                .collect::<BTreeSet<_>>();
            let mut list = String::new();
            for item in items {
                validate_name(item)?;
                let prefix = format!("{item}/");
                ensure!(
                    names.contains(item.as_str())
                        || names
                            .range(prefix.as_str()..)
                            .next()
                            .is_some_and(|s| s.starts_with(&prefix)),
                    "找不到所选文件"
                );
                list.push_str(&item.replace('/', "\\"));
                list.push('\n');
            }
            let mut tmp = tempfile::NamedTempFile::new()?;
            tmp.write_all(list.as_bytes())?;
            cmd.arg(format!("-i@{}", tmp.path().display()));
            selection = Some(tmp.into_temp_path());
        }
        cmd.arg("--").arg(file);
        if zip_io::is_zip(file) && !self.password.is_ascii() {
            zip_io::extract_utf8(self, file, staging.path(), items)?;
        } else {
            self.run(&mut cmd)?;
        }
        drop(selection);
        (self.progress)(99);
        let mut sizes = Vec::new();
        verify_tree(staging.path(), &mut sizes)?;
        if delete || (source.split() && items.is_empty()) {
            let mut expected: Vec<_> = entries.iter().filter(|e| !e.dir).map(|e| e.size).collect();
            ensure!(
                expected.len() == sizes.len(),
                "解压文件数与目录不一致，已保留原包"
            );
            if header.lines().any(|s| {
                matches!(
                    s,
                    "Type = 7z" | "Type = zip" | "Type = Rar" | "Type = Rar5" | "Type = tar"
                )
            }) {
                expected.sort_unstable();
                sizes.sort_unstable();
                ensure!(expected == sizes, "解压文件大小与目录不一致，已保留原包");
            }
        }
        ensure!(!self.stop.load(Ordering::Relaxed), "操作已取消");
        let roots = fs::read_dir(staging.path())?.collect::<std::io::Result<Vec<_>>>()?;
        ensure!(!roots.is_empty(), "没有可解压的文件");
        let result = if smart && roots.len() > 1 {
            validate_name(&source.stem)?;
            unique_move(staging.path(), &dest.join(&source.stem))?
        } else {
            let mut saved = Vec::new();
            for root in roots {
                match unique_move(&root.path(), &dest.join(root.file_name())) {
                    Ok(p) => saved.push(p),
                    Err(e) => bail!("已解压 {} 个顶层项目，后续写入失败：{e}", saved.len()),
                }
            }
            if saved.len() == 1 {
                saved.remove(0)
            } else {
                dest.to_owned()
            }
        };
        if let Some(files) = pinned {
            Pinned::delete(files, self.stop).with_context(|| {
                format!(
                    "已解压到 {}，但原包删除未完成，请检查源文件",
                    result.display()
                )
            })?;
        }
        Ok(result)
    }
    // Export just the selected objects, stripping their archive parents. A selection
    // from recursive search can include both a directory and one of its children.
    pub fn export(&self, file: &Path, root: &Path, items: &[String]) -> Result<Vec<PathBuf>> {
        ensure!(!items.is_empty(), "请选择要拖出的文件");
        let mut wanted = BTreeSet::new();
        for item in items {
            validate_name(item)?;
            wanted.insert(item.replace('\\', "/"));
        }
        let names: Vec<_> = wanted
            .iter()
            .filter(|s| !s.match_indices('/').any(|(i, _)| wanted.contains(&s[..i])))
            .cloned()
            .collect();
        let tree = root.join("tree");
        let output = root.join("files");
        fs::create_dir(&tree)?;
        fs::create_dir(&output)?;
        self.extract(file, Some(&tree), &names)?;
        let mut paths = Vec::with_capacity(names.len());
        for name in names {
            ensure!(!self.stop.load(Ordering::Relaxed), "操作已取消");
            let src = tree.join(name.replace('/', "\\"));
            let dest = output.join(src.file_name().context("文件名无效")?);
            paths.push(
                unique_move(&src, &dest)
                    .with_context(|| format!("无法准备拖出的文件：{}", src.display()))?,
            );
        }
        Ok(paths)
    }
    pub fn pack(&self, p: &Pack) -> Result<PathBuf> {
        ensure!(!p.inputs.is_empty(), "请先添加文件");
        ensure!(!p.output.exists(), "目标压缩包已存在，请更改文件名");
        ensure!(
            p.output
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(&p.format)),
            "扩展名与压缩格式不一致"
        );
        ensure!(matches!(p.level, 1 | 3 | 5 | 7 | 9), "无效的压缩级别");
        let method = match (p.format.as_str(), p.method.as_str()) {
            ("7z", "ZSTD") => Some("-m0=ZSTD"),
            ("7z", "LZMA2") => Some("-m0=LZMA2"),
            ("zip", "Deflate" | "ZSTD") => None,
            _ => bail!("不支持此压缩方式"),
        };
        let parent = p.output.parent().context("请选择输出位置")?;
        let dir = parent.canonicalize()?;
        let mut names = HashSet::new();
        let mut list = String::new();
        for path in &p.inputs {
            ensure!(
                path.is_absolute() && path.exists(),
                "源文件不存在：{}",
                path.display()
            );
            ensure!(
                !dir.starts_with(path.canonicalize()?),
                "压缩包不能保存在待压缩的文件夹内"
            );
            let name = path
                .file_name()
                .context("请勿压缩整个磁盘")?
                .to_string_lossy()
                .to_lowercase();
            ensure!(names.insert(name), "所选项目存在同名文件，请分开压缩");
            list.push_str(&path.to_string_lossy());
            list.push('\n');
        }
        let staging = tempfile::Builder::new()
            .prefix(".glasszip-")
            .tempdir_in(parent)?;
        let temp = staging.path().join(format!("data.{}", p.format));
        if let Some(method) = method {
            let paths = staging.path().join("inputs.txt");
            fs::write(&paths, list)?;
            let mut cmd = self.cmd(
                "a",
                if p.method == "LZMA2" {
                    Standard
                } else {
                    Extended
                },
            )?;
            cmd.arg(format!("-t{}", p.format))
                .arg(method)
                .arg(format!("-mx={}", p.level))
                .arg("-bso0");
            if !self.password.is_empty() {
                cmd.arg("-p");
                if p.hide {
                    cmd.arg("-mhe=on");
                }
            }
            cmd.arg(&temp).arg(format!("@{}", paths.display()));
            self.run(&mut cmd)?;
        } else {
            zip_io::write_zip(self, p, &temp)?;
        }
        move_new(&temp, &p.output).context("保存失败，请检查同名文件和目标目录权限")?;
        Ok(p.output.clone())
    }
}
#[cfg(test)]
#[path = "archive_tests.rs"]
mod tests;
