use crate::archive::EXT;
use anyhow::{Context, Result, ensure};
use std::{
    env, fs, io,
    path::PathBuf,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::HWND,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Shell::*, WindowsAndMessaging::*},
};
use winreg::{RegKey, enums::*};

const CLASSES: &str = r"Software\Classes";
const REGISTERED: &str = r"Software\RegisteredApplications";
const CAP: &str = r"Software\GlassZip\Capabilities";
const ICON_ID: &str = "{62C83B42-8F31-427F-8767-B2ABAB345214}";
const ID: &str = "GlassZip.Archive";
fn hkcu() -> RegKey {
    RegKey::predef(HKEY_CURRENT_USER)
}
pub fn web_cache() -> Result<PathBuf> {
    Ok(
        PathBuf::from(env::var_os("LOCALAPPDATA").context("未找到本地应用目录")?)
            .join("GlassZip/WebView"),
    )
}
// A packaged Shell invocation has a redirected LocalAppData. Keep small
// preference files in one shared per-user directory across both launch paths.
pub fn data() -> Result<PathBuf> {
    let path =
        PathBuf::from(env::var_os("USERPROFILE").context("未找到用户目录")?).join(".glasszip");
    if !path.exists() {
        fs::create_dir_all(&path)?;
        let local = PathBuf::from(env::var_os("LOCALAPPDATA").context("未找到本地应用目录")?);
        for name in ["look.json", "recent.json"] {
            for old in ["GlassZip", "ClearZip"] {
                let src = local.join(old).join(name);
                if src.is_file() && fs::copy(&src, path.join(name)).is_ok() {
                    break;
                }
            }
        }
    }
    Ok(path)
}
pub fn dark() -> bool {
    hkcu()
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_value::<u32, _>("AppsUseLightTheme"))
        .unwrap_or(1)
        == 0
}
pub fn fonts() -> Vec<String> {
    let mut list = vec![
        "Microsoft YaHei UI".to_string(),
        "Microsoft YaHei".into(),
        "Segoe UI".into(),
        "SimSun".into(),
        "KaiTi".into(),
    ];
    for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        if let Ok(key) =
            RegKey::predef(root).open_subkey(r"Software\Microsoft\Windows NT\CurrentVersion\Fonts")
        {
            for (name, _) in key.enum_values().flatten() {
                for family in name.split(" (").next().unwrap_or("").split(" & ") {
                    if !family.is_empty() {
                        list.push(family.to_owned())
                    }
                }
            }
        }
    }
    list.sort();
    list.dedup();
    list
}
fn exe() -> Result<String> {
    Ok(format!("\"{}\"", env::current_exe()?.display()))
}
fn ignore_missing(r: io::Result<()>) -> io::Result<()> {
    match r {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}
// A portable copy or another installation may now own these registrations.
pub fn uninstall_owned() -> Result<()> {
    if registered() {
        integrate(false)?;
    }
    Ok(())
}
pub fn registered() -> bool {
    hkcu()
        .open_subkey(format!(r"{CLASSES}\{ID}\shell\open\command"))
        .and_then(|k| k.get_value::<String, _>(""))
        .is_ok_and(|s| s == format!(r#"{} "%1""#, exe().unwrap_or_default()))
}

fn verb(root: &RegKey, key: &str, args: &str, title: &str, on: bool) -> Result<()> {
    let name = format!(r"{key}\shell\GlassZip.{args}");
    if !on {
        ignore_missing(root.delete_subkey_all(name))?;
        return Ok(());
    }
    let k = root.create_subkey(name)?.0;
    k.set_value("MUIVerb", &title)?;
    k.set_value("Icon", &format!("{},0", exe()?))?;
    if key.ends_with("\\.001") {
        k.set_value(
            "AppliesTo",
            &"System.FileName:~=\".7z.001\" OR System.FileName:~=\".zip.001\"",
        )?;
    }
    if args == "add" || args == "separate" {
        k.set_value("MultiSelectModel", &"Player")?;
        k.set_value(
            "ExplorerCommandHandler",
            &if args == "add" { ADD_ID } else { SEPARATE_ID },
        )?;
        ignore_missing(k.delete_subkey_all("command"))?;
        return Ok(());
    }
    k.set_value("MultiSelectModel", &"Single")?;
    k.create_subkey("command")?
        .0
        .set_value("", &format!(r#"{} --{} "%1""#, exe()?, args))?;
    Ok(())
}
const ADD_ID: &str = "{62C83B42-8F31-427F-8767-B2ABAB345211}";
const SEPARATE_ID: &str = "{62C83B42-8F31-427F-8767-B2ABAB345215}";
pub fn integrate(on: bool) -> Result<()> {
    let root = hkcu().create_subkey(CLASSES)?.0;
    let registered = hkcu().create_subkey(REGISTERED)?.0;
    let cmd = format!(r#"{} "%1""#, exe()?);
    let app = r"Applications\GlassZip.exe";
    let icon_class = format!(r"CLSID\{ICON_ID}");
    if on {
        let icon_dll = env::current_exe()?.with_file_name("glasszip_icons.dll");
        ensure!(icon_dll.is_file(), "缺少格式图标组件，请完整解压发布包。");
        let k = root
            .create_subkey(format!(r"{icon_class}\InprocServer32"))?
            .0;
        k.set_value("", &icon_dll.to_string_lossy().as_ref())?;
        k.set_value("ThreadingModel", &"Apartment")?;
        for name in [ID, app] {
            let k = root.create_subkey(name)?.0;
            k.set_value("", &"GlassZip")?;
            k.set_value("FriendlyAppName", &"GlassZip")?;
            k.create_subkey("DefaultIcon")?.0.set_value("", &"%1")?;
            k.create_subkey(r"shellex\IconHandler")?
                .0
                .set_value("", &ICON_ID)?;
            k.create_subkey(r"shell\open\command")?
                .0
                .set_value("", &cmd)?;
        }
        let k = hkcu().create_subkey(CAP)?.0;
        k.set_value("ApplicationName", &"GlassZip")?;
        k.set_value("ApplicationIcon", &format!("{},0", exe()?))?;
        k.set_value("ApplicationDescription", &"浏览、预览和解压常用压缩包")?;
        registered.set_value("GlassZip", &CAP)?;
    }
    for ext in EXT.iter().copied().chain(["001"]) {
        let key = format!(r"SystemFileAssociations\.{ext}");
        verb(&root, &key, "smart", "智能解压", on)?;
        verb(&root, &key, "extract", "解压到…", on)?;
        verb(&root, &key, "smart-delete", "智能解压并删除", on)?;
    }
    for (i, ext) in EXT.iter().enumerate() {
        let suffix = format!(".{ext}");
        let path = format!(r"{suffix}\OpenWithProgids");
        let prog_id = format!("{ID}.{ext}");
        if on {
            let k = root.create_subkey(&prog_id)?.0;
            k.set_value("", &format!("GlassZip {} 压缩包", ext.to_ascii_uppercase()))?;
            k.set_value("FriendlyAppName", &"GlassZip")?;
            k.create_subkey("DefaultIcon")?
                .0
                .set_value("", &format!("{},-{}", exe()?, 101 + i))?;
            k.create_subkey(r"shell\open\command")?
                .0
                .set_value("", &cmd)?;
            let choices = root.create_subkey(&path)?.0;
            ignore_missing(choices.delete_value(ID))?;
            choices.set_raw_value(
                &prog_id,
                &winreg::RegValue {
                    bytes: vec![].into(),
                    vtype: REG_NONE,
                },
            )?;
            root.create_subkey(format!(r"{app}\SupportedTypes"))?
                .0
                .set_value(&suffix, &"")?;
            hkcu()
                .create_subkey(format!(r"{CAP}\FileAssociations"))?
                .0
                .set_value(&suffix, &prog_id)?;
        } else {
            if let Ok(k) = root.open_subkey_with_flags(path, KEY_SET_VALUE) {
                ignore_missing(k.delete_value(ID))?;
                ignore_missing(k.delete_value(&prog_id))?;
            }
            ignore_missing(root.delete_subkey_all(&prog_id))?;
        }
    }
    for id in [ADD_ID, SEPARATE_ID] {
        let clsid = format!(r"CLSID\{id}");
        if on {
            let dll = env::current_exe()?.with_file_name("glasszip_shell.dll");
            ensure!(dll.is_file(), "缺少右键菜单组件，请完整解压发布包。");
            let k = root.create_subkey(format!(r"{clsid}\InprocServer32"))?.0;
            k.set_value("", &dll.to_string_lossy().as_ref())?;
            k.set_value("ThreadingModel", &"Apartment")?;
        } else {
            ignore_missing(root.delete_subkey_all(clsid))?;
        }
    }
    if !on {
        ignore_missing(root.delete_subkey_all(icon_class))?;
    }
    verb(&root, "AllFilesystemObjects", "add", "添加到压缩包…", on)?;
    verb(&root, "*", "separate", "分别解压到…", on)?;
    hkcu()
        .create_subkey(r"Software\GlassZip")?
        .0
        .set_value("MenusEnabled", &u32::from(on))?;
    if !on {
        ignore_missing(registered.delete_value("GlassZip"))?;
        ignore_missing(hkcu().delete_subkey_all(CAP))?;
        for name in [ID, app] {
            ignore_missing(root.delete_subkey_all(name))?;
        }
    }
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, null(), null()) };
    Ok(())
}
pub fn defaults() -> Result<()> {
    let path = wide("ms-settings:defaultapps?registeredAppUser=GlassZip");
    let r = unsafe {
        ShellExecuteW(
            null_mut(),
            null(),
            path.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    ensure!((r as isize) > 32, "无法打开 Windows 默认应用设置");
    Ok(())
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

struct PasswordPrompt {
    file: Vec<u16>,
    hint: Vec<u16>,
    value: String,
}

// DialogBoxParamW is synchronous and keeps the prompt on the caller's stack.
unsafe extern "system" fn password_proc(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    unsafe {
        match msg {
            WM_INITDIALOG => {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, l);
                let prompt = &*(l as *const PasswordPrompt);
                SetDlgItemTextW(hwnd, 1001, prompt.file.as_ptr());
                SetDlgItemTextW(hwnd, 1002, prompt.hint.as_ptr());
            }
            WM_COMMAND if w as u16 == IDOK as u16 => {
                let mut buf = [0u16; 514];
                let n = GetDlgItemTextW(hwnd, 1003, buf.as_mut_ptr(), buf.len() as i32);
                let value = String::from_utf16_lossy(&buf[..n as usize]);
                if value.is_empty() || value.len() > 512 {
                    SetDlgItemTextW(hwnd, 1002, wide("请输入有效密码（最多 512 字节）").as_ptr());
                    return 1;
                }
                let prompt = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PasswordPrompt;
                (*prompt).value = value;
                EndDialog(hwnd, IDOK as isize);
            }
            WM_COMMAND if w as u16 == IDCANCEL as u16 => {
                EndDialog(hwnd, IDCANCEL as isize);
            }
            _ => return 0,
        }
    }
    1
}

pub fn ask_password(path: &std::path::Path, retry: bool, delete: bool) -> Result<Option<String>> {
    let hint = if retry {
        "密码不正确，请重新输入"
    } else {
        "请输入压缩包密码"
    };
    let mut prompt = PasswordPrompt {
        file: wide(&path.to_string_lossy()),
        hint: wide(&format!(
            "{hint}{}",
            if delete {
                "（成功后永久删除原包）"
            } else {
                ""
            }
        )),
        value: String::new(),
    };
    let result = unsafe {
        DialogBoxParamW(
            GetModuleHandleW(null()),
            std::ptr::without_provenance(201),
            null_mut(),
            Some(password_proc),
            (&mut prompt as *mut PasswordPrompt) as isize,
        )
    };
    ensure!(result != -1, "无法显示密码输入框");
    Ok((result == IDOK as isize).then_some(prompt.value))
}
