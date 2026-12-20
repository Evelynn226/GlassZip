use crate::archive::EXT;
use anyhow::{Context, Result, ensure};
use std::{
    env, fs, io,
    path::PathBuf,
    process::Command,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Shell::*, WindowsAndMessaging::*},
};
use winreg::{RegKey, enums::*};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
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
pub fn startup(on: bool) -> Result<()> {
    let key = hkcu().create_subkey(RUN)?.0;
    if on {
        key.set_value("GlassZip", &format!("{} --silent", exe()?))?;
    } else {
        ignore_missing(key.delete_value("GlassZip"))?;
    }
    Ok(())
}
pub fn startup_on() -> bool {
    hkcu()
        .open_subkey(RUN)
        .and_then(|k| k.get_value::<String, _>("GlassZip"))
        .is_ok()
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
const TRAY: u32 = WM_APP + 41;
fn notify(hwnd: HWND, action: u32) -> bool {
    unsafe {
        let mut icon = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
            uCallbackMessage: TRAY,
            hIcon: LoadIconW(GetModuleHandleW(null()), std::ptr::without_provenance(1)),
            ..Default::default()
        };
        let tip = wide("GlassZip · 单击打开");
        icon.szTip[..tip.len()].copy_from_slice(&tip);
        Shell_NotifyIconW(action, &icon) != 0
    }
}
unsafe extern "system" fn tray_proc(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    unsafe {
        match msg {
            TRAY => {
                let mut choice = 0;
                match l as u32 {
                    WM_LBUTTONUP => choice = 1,
                    WM_RBUTTONUP => {
                        let menu = CreatePopupMenu();
                        AppendMenuW(menu, MF_STRING, 1, wide("打开 GlassZip").as_ptr());
                        AppendMenuW(menu, MF_STRING, 2, wide("添加到压缩包…").as_ptr());
                        AppendMenuW(menu, MF_SEPARATOR, 0, null());
                        AppendMenuW(menu, MF_STRING, 3, wide("退出托盘").as_ptr());
                        let mut pt = POINT::default();
                        GetCursorPos(&mut pt);
                        SetForegroundWindow(hwnd);
                        choice = TrackPopupMenu(
                            menu,
                            TPM_RIGHTBUTTON | TPM_RETURNCMD,
                            pt.x,
                            pt.y,
                            0,
                            hwnd,
                            null(),
                        );
                        DestroyMenu(menu);
                    }
                    _ => {}
                }
                if choice == 3 {
                    DestroyWindow(hwnd);
                } else if (choice == 1 || choice == 2)
                    && let Ok(path) = env::current_exe()
                {
                    let mut cmd = Command::new(path);
                    if choice == 2 {
                        cmd.arg("--add");
                    }
                    let _ = cmd.spawn();
                }
                0
            }
            WM_DESTROY => {
                notify(hwnd, NIM_DELETE);
                PostQuitMessage(0);
                0
            }
            _ if msg >= 0xc000
                && msg == RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) =>
            {
                notify(hwnd, NIM_ADD);
                0
            }
            _ => DefWindowProcW(hwnd, msg, w, l),
        }
    }
}
// Separate hidden message window. No WebView or glass capture runs at sign-in.
pub fn silent() -> Result<()> {
    unsafe {
        let class = wide("GlassZip.Tray.1");
        if !FindWindowW(class.as_ptr(), null()).is_null() {
            return Ok(());
        }
        let wc = WNDCLASSW {
            lpfnWndProc: Some(tray_proc),
            hInstance: GetModuleHandleW(null()),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        ensure!(RegisterClassW(&wc) != 0, "无法注册托盘窗口");
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            null(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            wc.hInstance,
            null(),
        );
        ensure!(!hwnd.is_null(), "无法创建托盘窗口");
        for _ in 0..10 {
            if notify(hwnd, NIM_ADD) {
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        anyhow::bail!("系统通知区域不可用")
    }
}
