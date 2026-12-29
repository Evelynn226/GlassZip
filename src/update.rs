//! Fetch only public release metadata. Links always point at the official project.
use anyhow::{Context, Result, ensure};
use semver::Version;
use std::{
    fs,
    os::windows::process::CommandExt,
    path::PathBuf,
    process::Command,
    time::{Duration, SystemTime},
};

pub const HOME: &str = "https://github.com/Evelynn226/GlassZip";
pub const RELEASES: &str = "https://github.com/Evelynn226/GlassZip/releases/latest";
const API: &str = "https://api.github.com/repos/Evelynn226/GlassZip/releases/latest";
const STAMP: &str = "app-checked-at";

#[derive(Default)]
pub enum Status {
    #[default]
    Idle,
    Checking,
    Current,
    Available(String),
    Failed(String),
}

// Reuse the most recent successful result in other windows. Only the
// window that actually checked GitHub needs to display a notification.
pub fn cached() -> Option<Status> {
    let path = crate::system::data().ok()?.join(STAMP);
    let modified = fs::metadata(&path).ok()?.modified().ok()?;
    if SystemTime::now().duration_since(modified).ok()? >= Duration::from_secs(86400) {
        return None;
    }
    let value = fs::read_to_string(path).ok()?;
    if value.is_empty() {
        return Some(Status::Current);
    }
    Some(
        newer(&value)
            .ok()?
            .map_or(Status::Current, Status::Available),
    )
}
fn newer(tag: &str) -> Result<Option<String>> {
    let version = Version::parse(tag.strip_prefix(['v', 'V']).unwrap_or(tag))
        .context("无法识别发布版本号")?;
    let local = Version::parse(env!("CARGO_PKG_VERSION"))?;
    Ok(
        (version.pre.is_empty() && version.cmp_precedence(&local).is_gt())
            .then(|| version.to_string()),
    )
}
fn parse(data: &[u8]) -> Result<Option<String>> {
    let v: serde_json::Value = serde_json::from_slice(data).context("发布信息格式无效")?;
    ensure!(
        v["draft"] == false && v["prerelease"] == false,
        "未找到正式版"
    );
    newer(v["tag_name"].as_str().context("未找到版本号")?)
}
fn request(url: &str, head: bool) -> Result<Vec<u8>> {
    let sys = std::env::var_os("SystemRoot").context("未找到系统目录")?;
    let mut c = Command::new(PathBuf::from(sys).join("System32/curl.exe"));
    c.creation_flags(0x08000000).args([
        "-q",
        "--silent",
        "--fail",
        "--proto",
        "=https",
        "--connect-timeout",
        "5",
        "--max-time",
        "12",
        "--max-filesize",
        "1048576",
        "--user-agent",
        concat!("GlassZip/", env!("CARGO_PKG_VERSION")),
    ]);
    if head {
        c.args(["--head", "-o", "NUL", "-w", "%{redirect_url}"]);
    }
    let output = c.arg(url).output().context("无法启动系统网络工具")?;
    ensure!(output.status.success(), "无法连接 GitHub，请检查网络后重试");
    Ok(output.stdout)
}
fn latest() -> Result<Option<String>> {
    match request(API, false) {
        Ok(data) => parse(&data),
        // GitHub's unauthenticated API can be rate limited. Read the release
        // redirect without following it or downloading the release page.
        Err(_) => {
            let url = String::from_utf8(request(RELEASES, true)?)?;
            newer(
                url.strip_prefix(&format!("{HOME}/releases/tag/"))
                    .context("未找到正式版信息")?,
            )
        }
    }
}
pub fn check() -> Status {
    match latest() {
        Ok(value) => {
            if let Ok(dir) = crate::system::data() {
                let _ = fs::write(dir.join(STAMP), value.as_deref().unwrap_or(""));
            }
            value.map_or(Status::Current, Status::Available)
        }
        Err(e) => Status::Failed(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_versions_only() -> Result<()> {
        assert_eq!(newer("0.8.0")?, None);
        assert_eq!(newer(concat!("v", env!("CARGO_PKG_VERSION")))?, None);
        assert_eq!(newer(concat!(env!("CARGO_PKG_VERSION"), "+build.8"))?, None);
        assert_eq!(newer("v2.0.0-rc.1")?, None);
        assert_eq!(newer("v1.10.0")?.as_deref(), Some("1.10.0"));
        assert!(newer("1.0.1/other").is_err());
        for (draft, pre) in [(false, true), (true, false), (false, false)] {
            let data = serde_json::json!({"draft":draft,"prerelease":pre,"tag_name":"1.0.1"});
            assert_eq!(parse(data.to_string().as_bytes()).is_ok(), !draft && !pre);
        }
        Ok(())
    }
    #[test]
    #[ignore = "checks public GitHub release metadata only"]
    fn live_release_test() -> Result<()> {
        eprintln!("Available upgrade: {:?}", latest()?);
        Ok(())
    }
}
