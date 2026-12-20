//! Only release tags from fixed upstream repositories are accepted. Updates are
//! staged beside the bundled engines; activation never overwrites working files.
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

const HIDDEN: u32 = 0x08000000;
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Standard,
    Extended,
    Zstd,
    Zip,
}
use Part::*;
const PARTS: [Part; 4] = [Standard, Extended, Zstd, Zip];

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
            Zstd => "zstd",
            Zip => "zip",
        }
    }
    fn repo(self) -> &'static str {
        match self {
            Standard => "ip7z/7zip",
            Extended => "mcmilk/7-Zip-zstd",
            Zstd => "meta/zstd",
            Zip => "zip-rs/zip2",
        }
    }
    fn bundled(self) -> String {
        match self {
            Standard => "26.06".into(),
            Extended => "v26.05-v1.5.7-R1".into(),
            Zstd => format!("v{}", env!("ZSTD_VERSION")),
            Zip => format!("v{}", env!("ZIP_VERSION")),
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
            _ => numeric(tag.strip_prefix('v')?, 3),
        }
    }
    fn asset(self, tag: &str) -> Option<String> {
        self.numbers(tag)?;
        match self {
            Standard => Some(format!("7z{}-x64.exe", tag.replace('.', ""))),
            Extended => Some(format!(
                "7z{}-zstd-x64.exe",
                tag.strip_prefix('v')?.split_once('-')?.0
            )),
            _ => None,
        }
    }
    fn marker(self, root: &Path) -> PathBuf {
        root.join(format!("{}.active", self.id()))
    }
    fn active(self, root: &Path) -> (String, PathBuf) {
        let base = self.bundled();
        if matches!(self, Standard | Extended)
            && let Ok(tag) = fs::read_to_string(self.marker(root))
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
    fn latest(self) -> Result<String> {
        let url = format!("https://github.com/{}/releases", self.repo());
        let response = request(&format!("{url}/latest"), Some(Path::new("NUL")))?;
        let tag = response
            .strip_prefix(&format!("{url}/tag/"))
            .context("无法识别发布地址")?;
        ensure!(self.numbers(tag).is_some(), "无法识别版本号");
        Ok(tag.to_owned())
    }
    fn status(self, root: &Path, check: bool) -> Value {
        let current = self.active(root).0;
        let latest = if check { self.latest().ok() } else { None };
        let newer = latest
            .as_ref()
            .is_some_and(|s| self.numbers(s) > self.numbers(&current));
        json!({"id":self.id(),"current":current,"latest":latest,"newer":newer,
               "installable":matches!(self,Standard|Extended),"updated":current!=self.bundled()})
    }
    fn download(self, root: &Path, tag: &str) -> Result<()> {
        let name = self.asset(tag).context("此组件随主程序更新")?;
        let base = format!("https://github.com/{}/releases", self.repo());
        let html = request(&format!("{base}/expanded_assets/{tag}"), None)?;
        let digest = asset_digest(&html, self.repo(), tag, &name)
            .context("官方发布页缺少对应文件的 SHA-256，已停止安装")?;
        let temp = tempfile::Builder::new()
            .prefix(".update-")
            .tempdir_in(root)
            .context("安装目录不可写")?;
        let package = temp.path().join("release.exe");
        request(&format!("{base}/download/{tag}/{name}"), Some(&package))?;
        verify(&package, digest)?;
        let stage = temp.path().join("component");
        fs::create_dir(&stage)?;
        // Extract fixed files only; do not start the downloaded installer.
        run(
            &root.join("7z.exe"),
            &stage,
            &[
                "e",
                "-y",
                "-aoa",
                "-bso0",
                "--",
                "../release.exe",
                "7z.exe",
                "7z.dll",
                "License.txt",
            ],
        )?;
        ensure!(
            complete(&stage) && stage.join("License.txt").is_file(),
            "压缩组件不完整"
        );
        smoke_test(self, &stage, temp.path())?;
        let dest = root.join(format!("{}-{tag}", self.id()));
        if dest.exists() {
            for file in ["7z.exe", "7z.dll", "License.txt"] {
                ensure!(
                    fs::read(dest.join(file))? == fs::read(stage.join(file))?,
                    "已有组件与发布包不一致"
                );
            }
        } else {
            fs::rename(stage, dest)?;
        }
        let mut marker = tempfile::NamedTempFile::new_in(root)?;
        marker.write_all(tag.as_bytes())?;
        marker.as_file().sync_all()?;
        marker.persist(self.marker(root))?;
        Ok(())
    }
}

fn asset_digest<'a>(html: &'a str, repo: &str, tag: &str, name: &str) -> Option<&'a str> {
    let link = format!("href=\"/{repo}/releases/download/{tag}/{name}\"");
    let row = html
        .split_once(&link)?
        .1
        .split("</li>")
        .next()?
        .split("<a ")
        .next()?;
    let value = row.split_once("sha256:")?.1;
    let digest = value.get(..64)?;
    (digest.bytes().all(|b| b.is_ascii_hexdigit())
        && !value.as_bytes().get(64)?.is_ascii_hexdigit())
    .then_some(digest)
}
fn verify(file: &Path, digest: &str) -> Result<()> {
    ensure!(file.metadata()?.len() <= 32 * 1024 * 1024, "下载超过限制");
    let hash = Sha256::digest(fs::read(file)?);
    ensure!(
        hash.iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
            .eq_ignore_ascii_case(digest),
        "下载文件校验失败，已保留当前版本"
    );
    Ok(())
}
fn request(url: &str, target: Option<&Path>) -> Result<String> {
    let system = std::env::var_os("SystemRoot").context("未找到系统目录")?;
    let mut c = Command::new(PathBuf::from(system).join("System32/curl.exe"));
    c.creation_flags(HIDDEN).args([
        "-q",
        "--fail",
        "--silent",
        "--show-error",
        "--location",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--max-redirs",
        "5",
        "--connect-timeout",
        "8",
        "--max-time",
        if url.contains("/download/") {
            "90"
        } else {
            "20"
        },
        "--max-filesize",
        "33554432",
        "--user-agent",
        concat!("GlassZip/", env!("CARGO_PKG_VERSION")),
    ]);
    if let Some(path) = target {
        c.args(["-w", "%{url_effective}", "-o"]).arg(path);
    }
    let output = c.arg(url).output().context("无法启动系统下载组件")?;
    ensure!(
        output.status.success(),
        "未能访问上游发布页，请检查网络后重试"
    );
    Ok(String::from_utf8(output.stdout)?)
}
fn run(exe: &Path, dir: &Path, args: &[&str]) -> Result<()> {
    let ok = Command::new(exe)
        .creation_flags(HIDDEN)
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?
        .success();
    ensure!(ok, "组件兼容性验证失败，已保留原版本");
    Ok(())
}
fn smoke_test(part: Part, stage: &Path, work: &Path) -> Result<()> {
    let cli = stage.join("7z.exe");
    fs::write(work.join("sample.txt"), "GlassZip")?;
    let method = if part == Standard {
        "-m0=LZMA2"
    } else {
        "-m0=ZSTD"
    };
    run(&cli, work, &["a", "-t7z", method, "probe.7z", "sample.txt"])?;
    run(&cli, work, &["x", "-y", "-oout", "probe.7z"])?;
    ensure!(
        fs::read(work.join("out/sample.txt"))? == b"GlassZip",
        "解压验证失败"
    );
    fs::write(
        work.join("sample.rar"),
        include_bytes!("../tests/sample.rar"),
    )?;
    run(&cli, work, &["t", "sample.rar"])?;
    Ok(())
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
pub fn status(check: bool) -> Result<Value> {
    let root = root()?;
    let list = thread::scope(|scope| {
        let base = &root;
        let tasks = PARTS.map(|p| scope.spawn(move || p.status(base, check)));
        tasks
            .into_iter()
            .map(|t| t.join().expect("version check"))
            .collect::<Vec<_>>()
    });
    Ok(json!({"type":"components","parts":list,"checked":check}))
}
pub fn update(id: &str, tag: &str, reset: bool) -> Result<Value> {
    let part = [Standard, Extended]
        .into_iter()
        .find(|p| p.id() == id)
        .context("请选择可更新的压缩组件")?;
    let root = root()?;
    if reset {
        fs::remove_file(part.marker(&root))?;
    } else {
        ensure!(
            part.numbers(tag) > part.numbers(&part.active(&root).0),
            "没有可用的新版本"
        );
        ensure!(part.latest()? == tag, "发布版本已变更，请重新检查");
        part.download(&root, tag)?;
    }
    let mut result = status(false)?;
    result["message"] = json!(if reset {
        "已恢复随包版本"
    } else {
        "更新完成，下次任务生效"
    });
    Ok(result)
}
pub fn due() -> bool {
    let Ok(dir) = crate::system::data() else {
        return false;
    };
    let file = dir.join("checked-at");
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let last = fs::read_to_string(&file)
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    if now.saturating_sub(last) < 86400 {
        return false;
    }
    fs::write(file, now.to_string()).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions_and_release_boundaries() {
        for part in PARTS {
            assert!(part.numbers(&part.bundled()).is_some())
        }
        assert!(Standard.numbers("26.10") > Standard.numbers("26.9"));
        assert!(Extended.numbers("v26.05-v1.5.7-R10") > Extended.numbers("v26.05-v1.5.7-R2"));
        for invalid in [
            "../26.06",
            "27.00-beta",
            "27.01/../a",
            "27.04.exe",
            "27.04\n",
        ] {
            assert!(Standard.asset(invalid).is_none())
        }
        let hash = "a".repeat(64);
        let html = format!(
            "<li><a href=\"/a/b/releases/download/1/file\"></a></li><li>sha256:{hash}</li>"
        );
        assert!(asset_digest(&html, "a/b", "1", "file").is_none());
        let file = tempfile::NamedTempFile::new().unwrap();
        assert!(verify(file.path(), &hash).is_err());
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
    #[test]
    #[ignore = "downloads the two current releases into an isolated temporary directory"]
    fn live_release_test() -> Result<()> {
        let report = status(true)?;
        eprintln!("{report}");
        assert!(
            report["parts"]
                .as_array()
                .unwrap()
                .iter()
                .all(|v| v["latest"].is_string())
        );
        let d = tempfile::tempdir()?;
        for f in ["7z.exe", "7z.dll"] {
            fs::copy(root()?.join(f), d.path().join(f))?;
        }
        for part in [Standard, Extended] {
            let tag = part.latest()?;
            part.download(d.path(), &tag)?;
            assert_eq!(fs::read_to_string(part.marker(d.path()))?, tag);
            eprintln!("{} {tag} verified", part.id());
        }
        Ok(())
    }
}
