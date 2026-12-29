//! Resolve bundled engines and retain compatibility with previously activated local engines.
use anyhow::{Result, ensure};
use std::{
    fs,
    path::{Path, PathBuf},
};
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Standard,
    Extended,
}
use Part::*;
pub fn root() -> Result<PathBuf> {
    #[cfg(test)]
    return Ok(Path::new(env!("CARGO_MANIFEST_DIR")).join("engine"));
    #[cfg(not(test))]
    Ok(std::env::current_exe()?.with_file_name("engine"))
}

fn numeric(s: &str, n: usize) -> Option<Vec<u32>> {
    let nums = s
        .split('.')
        .map(|s| {
            if s.is_empty() || s.len() > 6 || !s.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            s.parse().ok()
        })
        .collect::<Option<Vec<u32>>>()?;
    (nums.len() == n).then_some(nums)
}
impl Part {
    fn id(self) -> &'static str {
        match self {
            Standard => "standard",
            Extended => "extended",
        }
    }
    fn bundled(self) -> String {
        match self {
            Standard => "26.06".into(),
            Extended => "v26.05-v1.5.7-R1".into(),
        }
    }
    fn numbers(self, tag: &str) -> Option<Vec<u32>> {
        match self {
            Standard => numeric(tag, 2),
            Extended => {
                let (core, rest) = tag.strip_prefix('v')?.split_once("-v")?;
                let (zstd, rev) = rest.split_once("-R")?;
                let mut nums = numeric(core, 2)?;
                nums.extend(numeric(zstd, 3)?);
                nums.extend(numeric(rev, 1)?);
                Some(nums)
            }
        }
    }
    fn marker(self, root: &Path) -> PathBuf {
        root.join(format!("{}.active", self.id()))
    }
    fn active(self, root: &Path) -> (String, PathBuf) {
        let base = self.bundled();
        if let Ok(tag) = fs::read_to_string(self.marker(root))
            && self.numbers(&tag) > self.numbers(&base)
        {
            let dir = root.join(format!("{}-{tag}", self.id()));
            if complete(&dir) {
                return (tag, dir);
            }
        }
        (
            base,
            if self == Standard {
                root.join("standard")
            } else {
                root.to_owned()
            },
        )
    }
}
fn complete(path: &Path) -> bool {
    path.join("7z.exe").is_file() && path.join("7z.dll").is_file()
}
pub fn engine(part: Part) -> Result<PathBuf> {
    let path = part.active(&root()?).1;
    ensure!(
        complete(&path),
        "压缩组件缺失，请完整解压 GlassZip 发布包并保留 engine 文件夹。"
    );
    Ok(path.join("7z.exe"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions_and_release_boundaries() {
        assert!(Standard.numbers("26.10") > Standard.numbers("26.9"));
        assert!(Extended.numbers("v26.05-v1.5.7-R10") > Extended.numbers("v26.05-v1.5.7-R2"));
        for invalid in [
            "../26.06",
            "27.00-beta",
            "27.01/../a",
            "27.04.exe",
            "27.04\n",
        ] {
            assert!(Standard.numbers(invalid).is_none())
        }
    }
    #[test]
    fn offline_fallback() -> Result<()> {
        let d = tempfile::tempdir()?;
        fs::write(Standard.marker(d.path()), "27.00")?;
        assert_eq!(Standard.active(d.path()).0, Standard.bundled());
        let dir = d.path().join("standard-27.00");
        fs::create_dir(&dir)?;
        for name in ["7z.exe", "7z.dll"] {
            fs::write(dir.join(name), [])?;
        }
        assert_eq!(Standard.active(d.path()), ("27.00".to_string(), dir));
        assert_eq!(Extended.active(d.path()).0, Extended.bundled());
        fs::remove_file(Standard.marker(d.path()))?;
        assert_eq!(Standard.active(d.path()).0, Standard.bundled());
        Ok(())
    }
}
