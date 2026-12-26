use super::*;
use std::{
    collections::HashMap,
    fs::File,
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
};
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, DELETE, FILE_DISPOSITION_INFO, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FileDispositionInfo,
    GetFileInformationByHandle, SetFileInformationByHandle,
};

#[derive(Debug)]
pub(super) struct Source {
    pub first: PathBuf,
    pub stem: String,
    pub index: usize,
    pattern: Option<(String, usize, String)>,
}

impl Source {
    pub fn new(path: &Path) -> Self {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let lower = name.to_ascii_lowercase();
        let mut source = Self {
            first: path.to_owned(),
            stem: path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            index: 1,
            pattern: None,
        };
        let Some((base, ext)) = lower.rsplit_once('.') else {
            return source;
        };
        let (prefix, digits, suffix, stem) = if ext == "rar"
            && let Some((stem, digits)) = base.rsplit_once(".part")
        {
            (stem.len() + 5, digits, 4, stem.len())
        } else if ext.len() >= 3 && (base.ends_with(".7z") || base.ends_with(".zip")) {
            (base.len() + 1, ext, 0, base.rfind('.').unwrap())
        } else {
            return source;
        };
        if digits.is_empty() || digits.len() > 8 || !digits.bytes().all(|c| c.is_ascii_digit()) {
            return source;
        }
        let index = digits.parse::<usize>().unwrap();
        if index == 0 {
            return source;
        }
        let prefix = name[..prefix].to_string();
        let suffix = name[name.len() - suffix..].to_string();
        // part10.rar can belong to part1 or part01. Prefer matching padding.
        let mut width = digits.len();
        let first = |w: usize| path.with_file_name(format!("{prefix}{:0w$}{suffix}", 1));
        if index > 1 && !digits.starts_with('0') {
            while width > 1 && !first(width).is_file() {
                width -= 1;
            }
        }
        source.first = first(width);
        source.stem = name[..stem].to_string();
        source.pattern = Some((prefix, width, suffix));
        source.index = index;
        source
    }
    pub fn split(&self) -> bool {
        self.pattern.is_some()
    }
    pub fn check(&self) -> Result<()> {
        if self.split() {
            ensure!(
                self.first.is_file(),
                "缺少首卷 {}，请把全部分卷放在同一文件夹",
                self.first.file_name().unwrap().to_string_lossy()
            );
        }
        ensure!(self.first.is_file(), "压缩包不存在或已移动");
        Ok(())
    }
    pub(super) fn member(&self, n: usize) -> Result<PathBuf> {
        if n == 1 {
            return Ok(self.first.clone());
        }
        let (prefix, width, suffix) = self
            .pattern
            .as_ref()
            .context("无法确认分卷文件名，已保留原包")?;
        Ok(self
            .first
            .with_file_name(format!("{prefix}{n:0width$}{suffix}")))
    }
    pub fn count(&self, header: &str) -> Result<usize> {
        let count = field(header, "Volumes = ").unwrap_or(1);
        ensure!(
            count >= self.index && count <= 100000,
            "所选文件不在分卷组内，请检查分卷编号和完整性"
        );
        if self.split()
            && !self
                .first
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("rar"))
        {
            ensure!(
                header.lines().any(|s| s == "Type = Split")
                    && header
                        .lines()
                        .any(|s| matches!(s, "Type = 7z" | "Type = zip")),
                "分卷不完整或格式不正确"
            );
        }
        Ok(count)
    }
    // Only the volumes reported by the decoder are candidates. Never scan by glob.
    pub fn pin(&self, first: Pinned, header: &str) -> Result<Vec<Pinned>> {
        let count = self.count(header)?;
        let ext = self
            .first
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        ensure!(
            self.split() || EXT.contains(&ext.as_str()),
            "此文件类型不支持自动删除"
        );
        if count > 1 {
            ensure!(
                header
                    .lines()
                    .any(|s| s == "Type = Split" || s == "Multivolume = +"),
                "无法确认分卷组，已保留原包"
            );
        }
        ensure!(
            !header.lines().any(|s| s.starts_with("Tail Size = ")
                || s.starts_with("WARNINGS:")
                || s.starts_with("ERROR")),
            "压缩包中含有未识别的数据，已保留原包"
        );
        let mut files = vec![first];
        for n in 2..=count {
            files.push(Pinned::open(self.member(n)?)?);
        }
        let size = files.iter().map(|f| f.info.len()).sum::<u64>();
        if count > 1 {
            ensure!(
                field(header, "Total Physical Size = ") == Some(size),
                "无法核实分卷大小，已保留原包"
            );
        }
        Ok(files)
    }
}
fn field<T: std::str::FromStr>(header: &str, key: &str) -> Option<T> {
    header
        .lines()
        .find_map(|s| s.strip_prefix(key))?
        .parse()
        .ok()
}

// Keep the largest selected index so that a missing intermediate part cannot
// silently turn a batch selection into a successful extraction of a shorter set.
pub fn distinct(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut groups = HashMap::new();
    let mut jobs: Vec<(usize, PathBuf)> = Vec::new();
    for path in paths {
        let source = Source::new(&path);
        let key = source.first.to_string_lossy().to_lowercase();
        let i = *groups.entry(key).or_insert(jobs.len());
        if i == jobs.len() {
            jobs.push((source.index, path))
        } else if source.index > jobs[i].0 {
            jobs[i] = (source.index, path);
        }
    }
    jobs.into_iter().map(|(_, p)| p).collect()
}

// Keep the source open for reading throughout extraction. Reopen by name
// only to obtain DELETE access after the decoder exits, and compare file IDs
// before marking any handle for deletion. No path-based delete after a check.
pub(super) struct Pinned {
    path: PathBuf,
    handle: File,
    info: fs::Metadata,
}
fn identity(file: &File) -> Result<(u32, u32, u32)> {
    let mut id = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut id) } == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok((id.dwVolumeSerialNumber, id.nFileIndexHigh, id.nFileIndexLow))
}
impl Pinned {
    pub fn open(path: PathBuf) -> Result<Self> {
        let handle = File::options()
            .read(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(&path)?;
        let info = handle.metadata()?;
        ensure!(
            info.is_file() && info.file_attributes() & 0x400 == 0 && !info.permissions().readonly(),
            "无法自动删除只读文件或链接，请使用普通智能解压"
        );
        Ok(Self { path, handle, info })
    }
    fn for_deletion(&self) -> Result<File> {
        let file = File::options()
            .access_mode(DELETE | FILE_READ_ATTRIBUTES)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(&self.path)?;
        ensure!(
            identity(&file)? == identity(&self.handle)?,
            "源文件已被替换"
        );
        Ok(file)
    }
    pub fn delete(files: Vec<Self>, stop: &AtomicBool) -> Result<()> {
        let handles = files
            .iter()
            .map(Self::for_deletion)
            .collect::<Result<Vec<_>>>()?;
        ensure!(!stop.load(Ordering::Relaxed), "操作已取消");
        let mark = |file: &File, delete: bool| -> std::io::Result<()> {
            let flag = FILE_DISPOSITION_INFO { DeleteFile: delete };
            if unsafe {
                SetFileInformationByHandle(
                    file.as_raw_handle(),
                    FileDispositionInfo,
                    (&flag as *const FILE_DISPOSITION_INFO).cast(),
                    std::mem::size_of_val(&flag) as u32,
                )
            } == 0
            {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        };
        for (i, f) in handles.iter().enumerate() {
            if let Err(e) = mark(f, true) {
                for prev in &handles[..i] {
                    let _ = mark(prev, false);
                }
                return Err(e.into());
            }
        }
        Ok(())
    }
}
