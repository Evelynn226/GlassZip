//! Explorer calls the same selection handler from the modern flyout and classic verb.
use std::{
    cell::Cell,
    ffi::c_void,
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
};
use windows::Win32::{
    Foundation::*,
    System::{Com::*, LibraryLoader::*},
    UI::Shell::*,
};
use windows_core::{
    BOOL, GUID, HRESULT, HSTRING, IUnknown, Interface, PCWSTR, PWSTR, Ref, Result, implement,
};

pub const ROOT: GUID = GUID::from_u128(0x62c83b42_8f31_427f_8767_b2abab345210);
pub const ADD: GUID = GUID::from_u128(0x62c83b42_8f31_427f_8767_b2abab345211);
const SMART: GUID = GUID::from_u128(0x62c83b42_8f31_427f_8767_b2abab345212);
const EXTRACT: GUID = GUID::from_u128(0x62c83b42_8f31_427f_8767_b2abab345213);
pub const SEPARATE: GUID = GUID::from_u128(0x62c83b42_8f31_427f_8767_b2abab345215);
const DELETE_ARCHIVE: GUID = GUID::from_u128(0x62c83b42_8f31_427f_8767_b2abab345216);
const CHILDREN: [GUID; 5] = [SMART, EXTRACT, SEPARATE, ADD, DELETE_ARCHIVE];
static LIVE: AtomicUsize = AtomicUsize::new(0);
struct Lifetime;
impl Lifetime {
    fn new() -> Self {
        LIVE.fetch_add(1, Ordering::SeqCst);
        Self
    }
}
impl Drop for Lifetime {
    fn drop(&mut self) {
        LIVE.fetch_sub(1, Ordering::SeqCst);
    }
}

fn app() -> Result<PathBuf> {
    unsafe {
        let mut module = HMODULE::default();
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            PCWSTR(DllGetClassObject as *const u16),
            &mut module,
        )?;
        let mut path = [0u16; 32768];
        let n = GetModuleFileNameW(Some(module), &mut path) as usize;
        if n == 0 || n >= path.len() {
            return Err(E_FAIL.into());
        }
        Ok(PathBuf::from(String::from_utf16_lossy(&path[..n])).with_file_name("GlassZip.exe"))
    }
}
fn path(items: &IShellItemArray, i: u32) -> Result<String> {
    unsafe {
        let name = items.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let result = name.to_string();
        CoTaskMemFree(Some(name.0.cast()));
        result.map_err(|_| E_INVALIDARG.into())
    }
}
fn archive_name(p: &str) -> bool {
    let p = p.to_ascii_lowercase();
    p.rsplit_once('.').is_some_and(|(base, ext)| {
        matches!(
            ext,
            "7z" | "zip" | "rar" | "tar" | "gz" | "bz2" | "xz" | "zst"
        ) || ((base.ends_with(".7z") || base.ends_with(".zip"))
            && (3..=8).contains(&ext.len())
            && ext.bytes().all(|n| n.is_ascii_digit())
            && !ext.trim_matches('0').is_empty())
    })
}
fn archives(items: &IShellItemArray, multiple: bool) -> bool {
    let count = unsafe { items.GetCount() }.unwrap_or_default();
    count > 0
        && (count > 1) == multiple
        && (0..count).all(|i| path(items, i).is_ok_and(|s| archive_name(&s)))
}
pub fn selection(items: &IShellItemArray) -> Result<Vec<String>> {
    (0..unsafe { items.GetCount()? })
        .map(|i| path(items, i))
        .collect()
}
fn title(id: GUID) -> &'static str {
    if id == ROOT {
        "GlassZip"
    } else if id == SMART {
        "智能解压"
    } else if id == EXTRACT {
        "解压到…"
    } else if id == DELETE_ARCHIVE {
        "智能解压并删除"
    } else if id == SEPARATE {
        "分别解压到…"
    } else {
        "添加到压缩包…"
    }
}
#[implement(IExplorerCommand)]
struct Verb {
    id: GUID,
    _live: Lifetime,
}
fn verb(id: GUID) -> IExplorerCommand {
    Verb {
        id,
        _live: Lifetime::new(),
    }
    .into()
}
impl IExplorerCommand_Impl for Verb_Impl {
    fn GetTitle(&self, _: Ref<IShellItemArray>) -> Result<PWSTR> {
        unsafe { SHStrDupW(&HSTRING::from(title(self.id))) }
    }
    fn GetIcon(&self, _: Ref<IShellItemArray>) -> Result<PWSTR> {
        unsafe { SHStrDupW(&HSTRING::from(format!("{},0", app()?.display()))) }
    }
    fn GetToolTip(&self, _: Ref<IShellItemArray>) -> Result<PWSTR> {
        if self.id == DELETE_ARCHIVE {
            return unsafe {
                SHStrDupW(windows_core::w!(
                    "整包解压成功后永久删除原包及其分卷，不经过回收站"
                ))
            };
        }
        Err(E_NOTIMPL.into())
    }
    fn GetCanonicalName(&self) -> Result<GUID> {
        Ok(self.id)
    }
    fn GetState(&self, items: Ref<IShellItemArray>, _: BOOL) -> Result<u32> {
        if self.id == ROOT
            && !unsafe {
                SHRegGetBoolUSValueW(
                    windows_core::w!("Software\\GlassZip"),
                    windows_core::w!("MenusEnabled"),
                    false,
                    true,
                )
            }
            .as_bool()
        {
            return Ok(ECS_HIDDEN.0 as u32);
        }
        let available = items.as_ref().is_some_and(|a| {
            if self.id == ROOT || self.id == ADD {
                unsafe { a.GetCount().unwrap_or(0) > 0 && path(a, 0).is_ok() }
            } else {
                archives(a, self.id == SEPARATE)
            }
        });
        Ok(if available { ECS_ENABLED } else { ECS_HIDDEN }.0 as u32)
    }
    fn GetFlags(&self) -> Result<u32> {
        Ok(if self.id == ROOT {
            ECF_HASSUBCOMMANDS.0 as u32
        } else {
            0
        })
    }
    fn EnumSubCommands(&self) -> Result<IEnumExplorerCommand> {
        if self.id != ROOT {
            return Err(E_NOTIMPL.into());
        }
        Ok(commands(0))
    }
    fn Invoke(&self, items: Ref<IShellItemArray>, _: Ref<IBindCtx>) -> Result<()> {
        let items = items.ok()?;
        let mut cmd = Command::new(app()?);
        if self.id == ADD || (self.id == SEPARATE && archives(items, true)) {
            let paths = selection(items)?;
            if paths.is_empty() || paths.iter().any(|p| p.contains(['\r', '\n'])) {
                return Err(E_INVALIDARG.into());
            }
            // Pipe UTF-8 directly to the one new window. No command-line length limit.
            let mut child = cmd
                .arg(if self.id == ADD {
                    "--add-stdin"
                } else {
                    "--separate-stdin"
                })
                .stdin(Stdio::piped())
                .spawn()
                .map_err(|_| E_FAIL)?;
            let mut pipe = child.stdin.take().ok_or(E_FAIL)?;
            pipe.write_all(paths.join("\n").as_bytes())
                .map_err(|_| E_FAIL)?;
        } else if [SMART, EXTRACT, DELETE_ARCHIVE].contains(&self.id) && archives(items, false) {
            cmd.arg(if self.id == SMART {
                "--smart"
            } else if self.id == DELETE_ARCHIVE {
                "--smart-delete"
            } else {
                "--extract"
            })
            .arg(path(items, 0)?)
            .spawn()
            .map_err(|_| E_FAIL)?;
        } else {
            return Err(E_INVALIDARG.into());
        }
        Ok(())
    }
}
#[implement(IEnumExplorerCommand)]
struct Commands {
    index: Cell<usize>,
    _live: Lifetime,
}
fn commands(index: usize) -> IEnumExplorerCommand {
    Commands {
        index: Cell::new(index),
        _live: Lifetime::new(),
    }
    .into()
}
impl IEnumExplorerCommand_Impl for Commands_Impl {
    fn Next(
        &self,
        count: u32,
        output: *mut Option<IExplorerCommand>,
        fetched: *mut u32,
    ) -> HRESULT {
        if output.is_null() || (count != 1 && fetched.is_null()) {
            return E_POINTER;
        }
        let start = self.index.get();
        let n = (count as usize).min(CHILDREN.len() - start);
        for (i, &id) in CHILDREN[start..start + n].iter().enumerate() {
            unsafe {
                output.add(i).write(Some(verb(id)));
            }
        }
        self.index.set(start + n);
        if !fetched.is_null() {
            unsafe { fetched.write(n as u32) }
        }
        if n == count as usize { S_OK } else { S_FALSE }
    }
    fn Skip(&self, n: u32) -> Result<()> {
        self.index
            .set((self.index.get() + n as usize).min(CHILDREN.len()));
        Ok(())
    }
    fn Reset(&self) -> Result<()> {
        self.index.set(0);
        Ok(())
    }
    fn Clone(&self) -> Result<IEnumExplorerCommand> {
        Ok(commands(self.index.get()))
    }
}
#[implement(IClassFactory)]
struct Factory {
    id: GUID,
    _live: Lifetime,
}
impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<IUnknown>,
        iid: *const GUID,
        out: *mut *mut c_void,
    ) -> Result<()> {
        if iid.is_null() || out.is_null() {
            return Err(E_POINTER.into());
        }
        unsafe { out.write(std::ptr::null_mut()) };
        if !outer.is_null() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        unsafe { verb(self.id).query(iid, out).ok() }
    }
    fn LockServer(&self, on: BOOL) -> Result<()> {
        if on.as_bool() {
            LIVE.fetch_add(1, Ordering::SeqCst);
        } else {
            LIVE.fetch_sub(1, Ordering::SeqCst);
        }
        Ok(())
    }
}
/// # Safety
/// COM provides two readable GUIDs and a writable interface pointer.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllGetClassObject(
    clsid: *const GUID,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    if clsid.is_null() || iid.is_null() || out.is_null() {
        return E_POINTER;
    }
    unsafe { out.write(std::ptr::null_mut()) };
    let id = unsafe { *clsid };
    if id != ROOT && id != ADD && id != SEPARATE {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let f: IClassFactory = Factory {
        id,
        _live: Lifetime::new(),
    }
    .into();
    unsafe { f.query(iid, out) }
}
#[unsafe(no_mangle)]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    if LIVE.load(Ordering::SeqCst) == 0 {
        S_OK
    } else {
        S_FALSE
    }
}
