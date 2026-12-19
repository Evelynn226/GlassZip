//! Legacy installations associated multiple extensions with one ProgID.
//! Resolve only the file suffix. No archive content is read inside Explorer.
use std::{
    cell::Cell,
    ffi::c_void,
    sync::atomic::{AtomicUsize, Ordering},
};
use windows::Win32::{
    Foundation::*,
    System::{Com::*, LibraryLoader::*},
    UI::{Shell::*, WindowsAndMessaging::HICON},
};
use windows_core::{
    BOOL, GUID, HRESULT, IUnknown, Interface, PCWSTR, PWSTR, Ref, Result, implement,
};

#[path = "../../src/formats.rs"]
mod formats;
const CLSID: GUID = GUID::from_u128(0x62c83b42_8f31_427f_8767_b2abab345214);
static LIVE: AtomicUsize = AtomicUsize::new(0);
struct Count;
impl Count {
    fn new() -> Self {
        LIVE.fetch_add(1, Ordering::SeqCst);
        Self
    }
}
impl Drop for Count {
    fn drop(&mut self) {
        LIVE.fetch_sub(1, Ordering::SeqCst);
    }
}

#[implement(IPersistFile, IExtractIconW)]
struct Icon {
    index: Cell<i32>,
    _life: Count,
}
impl IPersist_Impl for Icon_Impl {
    fn GetClassID(&self) -> Result<GUID> {
        Ok(CLSID)
    }
}
impl IPersistFile_Impl for Icon_Impl {
    fn IsDirty(&self) -> HRESULT {
        S_FALSE
    }
    fn Load(&self, file: &PCWSTR, _: STGM) -> Result<()> {
        if file.is_null() {
            return Err(E_POINTER.into());
        }
        let path = String::from_utf16_lossy(unsafe { file.as_wide() });
        let index = path
            .rsplit_once('.')
            .and_then(|(_, s)| formats::EXT.iter().position(|e| e.eq_ignore_ascii_case(s)));
        self.index.set(index.map_or(0, |i| -(101 + i as i32)));
        Ok(())
    }
    fn Save(&self, _: &PCWSTR, _: BOOL) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn SaveCompleted(&self, _: &PCWSTR) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn GetCurFile(&self) -> Result<PWSTR> {
        Err(E_NOTIMPL.into())
    }
}
fn location() -> Result<Vec<u16>> {
    let mut module = HMODULE::default();
    let mut name = vec![0u16; 32768];
    unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            PCWSTR(DllGetClassObject as *const u16),
            &mut module,
        )?;
        let n = GetModuleFileNameW(Some(module), &mut name) as usize;
        if n == 0 || n >= name.len() {
            return Err(E_FAIL.into());
        }
        let end = name[..n].iter().rposition(|&c| c == 92).ok_or(E_FAIL)?;
        name.truncate(end + 1);
        name.extend("GlassZip.exe".encode_utf16().chain([0]));
    }
    Ok(name)
}
impl IExtractIconW_Impl for Icon_Impl {
    fn GetIconLocation(
        &self,
        _: u32,
        buf: PWSTR,
        max: u32,
        index: *mut i32,
        flags: *mut u32,
    ) -> Result<()> {
        if buf.is_null() || index.is_null() || flags.is_null() {
            return Err(E_POINTER.into());
        }
        let name = location()?;
        if name.len() > max as usize {
            return Err(E_FAIL.into());
        }
        unsafe {
            std::ptr::copy_nonoverlapping(name.as_ptr(), buf.0, name.len());
            index.write(self.index.get());
            flags.write(GIL_PERINSTANCE);
        }
        Ok(())
    }
    fn Extract(
        &self,
        _: &PCWSTR,
        _: u32,
        large: *mut HICON,
        small: *mut HICON,
        size: u32,
    ) -> Result<()> {
        let name = location()?;
        unsafe {
            SHDefExtractIconW(
                PCWSTR(name.as_ptr()),
                self.index.get(),
                0,
                (!large.is_null()).then_some(large),
                (!small.is_null()).then_some(small),
                size,
            )
            .ok()
        }
    }
}
#[implement(IClassFactory)]
struct Factory {
    _life: Count,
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
        let icon: IExtractIconW = Icon {
            index: Cell::new(0),
            _life: Count::new(),
        }
        .into();
        unsafe { icon.query(iid, out).ok() }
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
/// COM supplies pointers to two GUIDs and one writable result.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllGetClassObject(
    id: *const GUID,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    if id.is_null() || iid.is_null() || out.is_null() {
        return E_POINTER;
    }
    unsafe { out.write(std::ptr::null_mut()) };
    if unsafe { *id } != CLSID {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let factory: IClassFactory = Factory {
        _life: Count::new(),
    }
    .into();
    unsafe { factory.query(iid, out) }
}
#[unsafe(no_mangle)]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    if LIVE.load(Ordering::SeqCst) == 0 {
        S_OK
    } else {
        S_FALSE
    }
}
