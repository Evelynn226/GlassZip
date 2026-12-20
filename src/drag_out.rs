//! A copy-only Windows drag. OLE starts while the mouse is down, independently
//! of how long it takes to extract a solid archive. Only external targets get paths.
use crate::archive::Job;
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};
use tempfile::TempDir;
use windows::Win32::{
    Foundation::*,
    System::{Com::*, DataExchange::RegisterClipboardFormatW, Memory::*, Ole::*},
    UI::{
        Input::KeyboardAndMouse::*,
        Shell::{DROPFILES, SHCreateStdEnumFmtEtc, SHDoDragDrop},
        WindowsAndMessaging::*,
    },
};
use windows_core::{BOOL, HRESULT, Ref, Result as ComResult, implement, w};

const RETAIN: Duration = Duration::from_secs(15 * 60);
fn cache() -> PathBuf {
    std::env::temp_dir().join("GlassZip-Drops")
}

// A target may read the files after returning from Drop. Leave a grace period,
// including across exit, then reclaim only expired exports owned by this app.
pub fn sweep() {
    let Ok(entries) = fs::read_dir(cache()) else {
        return;
    };
    for entry in entries.flatten() {
        if !entry.file_name().to_string_lossy().starts_with("drop-")
            || !entry.file_type().is_ok_and(|ty| ty.is_dir())
        {
            continue;
        }
        let path = entry.path();
        let stamp = path.join(".glasszip-expire");
        if stamp
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > RETAIN)
        {
            let _ = fs::remove_dir_all(path);
        }
    }
}
struct Export {
    dir: TempDir,
    paths: Vec<PathBuf>,
}
fn prepare(file: &Path, items: &[String], password: &str, stop: &AtomicBool) -> Result<Export> {
    let base = cache();
    fs::create_dir_all(&base)?;
    let dir = tempfile::Builder::new().prefix("drop-").tempdir_in(base)?;
    let job = Job {
        password,
        stop,
        progress: &|_| {},
    };
    let paths = job.export(file, dir.path(), items)?;
    Ok(Export { dir, paths })
}
type Prepared = Arc<OnceLock<Result<Export>>>;
#[implement(IDataObject)]
struct FileTransfer {
    owner: isize,
    preferred: u16,
    prepared: Prepared,
    cancel: Arc<AtomicBool>,
}
fn data_object(owner: isize, prepared: Prepared, cancel: Arc<AtomicBool>) -> IDataObject {
    let preferred = unsafe { RegisterClipboardFormatW(w!("Preferred DropEffect")) as u16 };
    FileTransfer {
        owner,
        preferred,
        prepared,
        cancel,
    }
    .into()
}
fn format(id: u16) -> FORMATETC {
    FORMATETC {
        cfFormat: id,
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
        ..Default::default()
    }
}

fn memory(bytes: &[u8]) -> ComResult<STGMEDIUM> {
    // The receiving process owns the movable buffer until ReleaseStgMedium.
    unsafe {
        let handle = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
        let data = GlobalLock(handle).cast::<u8>();
        if data.is_null() {
            let _ = GlobalFree(Some(handle));
            return Err(E_OUTOFMEMORY.into());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), data, bytes.len());
        let _ = GlobalUnlock(handle);
        Ok(STGMEDIUM {
            tymed: TYMED_HGLOBAL.0 as u32,
            u: STGMEDIUM_0 { hGlobal: handle },
            ..Default::default()
        })
    }
}
fn file_list(paths: &[PathBuf]) -> ComResult<STGMEDIUM> {
    // DROPFILES followed by a double-null-terminated UTF-16 path list.
    let mut bytes = vec![0u8; size_of::<DROPFILES>()];
    bytes[..4].copy_from_slice(&(size_of::<DROPFILES>() as u32).to_le_bytes());
    let wide = std::mem::offset_of!(DROPFILES, fWide);
    bytes[wide..wide + 4].copy_from_slice(&1u32.to_le_bytes());
    for p in paths {
        bytes.extend(
            p.as_os_str()
                .encode_wide()
                .chain([0])
                .flat_map(u16::to_le_bytes),
        );
    }
    bytes.extend([0, 0]);
    memory(&bytes)
}
fn inside(owner: isize) -> bool {
    if owner == 0 {
        return false;
    }
    unsafe {
        let mut p = POINT::default();
        GetCursorPos(&mut p).is_ok() && GetAncestor(WindowFromPoint(p), GA_ROOT).0 as isize == owner
    }
}
fn down(vk: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(vk.0 as i32) < 0 }
}
impl IDataObject_Impl for FileTransfer_Impl {
    fn QueryGetData(&self, ptr: *const FORMATETC) -> HRESULT {
        let Some(f) = (unsafe { ptr.as_ref() }) else {
            return E_POINTER;
        };
        if f.tymed & TYMED_HGLOBAL.0 as u32 != 0
            && f.dwAspect == DVASPECT_CONTENT.0
            && (f.cfFormat == CF_HDROP.0 || f.cfFormat == self.preferred)
        {
            S_OK
        } else {
            DV_E_FORMATETC
        }
    }
    fn GetData(&self, ptr: *const FORMATETC) -> ComResult<STGMEDIUM> {
        self.QueryGetData(ptr).ok()?;
        if unsafe { (*ptr).cfFormat } == self.preferred {
            return memory(&DROPEFFECT_COPY.0.to_le_bytes());
        }
        // Wry probes CF_HDROP on DragEnter, even while the pointer is over the source.
        if inside(self.owner) {
            return Err(DV_E_FORMATETC.into());
        }
        loop {
            if let Some(result) = self.prepared.get() {
                return match result {
                    Ok(batch) => file_list(&batch.paths),
                    Err(_) => Err(E_FAIL.into()),
                };
            }
            if self.cancel.load(Ordering::Relaxed) || down(VK_ESCAPE) {
                self.cancel.store(true, Ordering::Relaxed);
                return Err(E_ABORT.into());
            }
            thread::sleep(Duration::from_millis(16));
        }
    }
    fn EnumFormatEtc(&self, dir: u32) -> ComResult<IEnumFORMATETC> {
        if dir != DATADIR_GET.0 as u32 {
            return Err(E_NOTIMPL.into());
        }
        unsafe { SHCreateStdEnumFmtEtc(&[format(CF_HDROP.0), format(self.preferred)]) }
    }
    fn GetDataHere(&self, _: *const FORMATETC, _: *mut STGMEDIUM) -> ComResult<()> {
        Err(E_NOTIMPL.into())
    }
    fn GetCanonicalFormatEtc(&self, _: *const FORMATETC, _: *mut FORMATETC) -> HRESULT {
        E_NOTIMPL
    }
    fn SetData(&self, _: *const FORMATETC, _: *const STGMEDIUM, _: BOOL) -> ComResult<()> {
        Err(E_NOTIMPL.into())
    }
    fn DAdvise(&self, _: *const FORMATETC, _: u32, _: Ref<IAdviseSink>) -> ComResult<u32> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }
    fn DUnadvise(&self, _: u32) -> ComResult<()> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }
    fn EnumDAdvise(&self) -> ComResult<IEnumSTATDATA> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }
}
struct Ole;
impl Drop for Ole {
    fn drop(&mut self) {
        unsafe { OleUninitialize() }
    }
}

pub fn start(owner: isize, file: PathBuf, items: Vec<String>, password: String) -> Result<bool> {
    ensure!(
        file.is_absolute() && !items.is_empty(),
        "请选择要拖出的文件"
    );
    let key = if unsafe { GetSystemMetrics(SM_SWAPBUTTON) } == 0 {
        VK_LBUTTON
    } else {
        VK_RBUTTON
    };
    if !down(key) {
        return Ok(false);
    }
    unsafe { OleInitialize(None) }?;
    let _ole = Ole;
    let ready = Prepared::default();
    let stop = Arc::new(AtomicBool::new(false));
    let data = data_object(owner, ready.clone(), stop.clone());
    let worker = {
        let ready = ready.clone();
        let stop = stop.clone();
        thread::spawn(move || {
            let result = std::panic::catch_unwind(|| prepare(&file, &items, &password, &stop))
                .unwrap_or_else(|_| Err(anyhow::anyhow!("未能准备拖出文件")));
            let _ = ready.set(result);
        })
    };
    let result = unsafe {
        let _ = ReleaseCapture();
        SHDoDragDrop(Some(HWND(owner as _)), &data, None, DROPEFFECT_COPY)
    };
    drop(data);
    let copied = result.as_ref().is_ok_and(|e| *e != DROPEFFECT_NONE);
    if !copied {
        stop.store(true, Ordering::Relaxed);
    }
    worker
        .join()
        .map_err(|_| anyhow::anyhow!("未能准备拖出文件"))?;
    let batch = ready.get().context("无法读取拖出结果")?;
    if let Err(e) = batch
        && !e.to_string().contains("操作已取消")
    {
        anyhow::bail!("{e:#}");
    }
    result.context("无法启动系统拖放")?;
    if copied && let Ok(batch) = batch {
        fs::write(batch.dir.path().join(".glasszip-expire"), [])?;
        thread::spawn(move || {
            thread::sleep(RETAIN);
            drop(ready);
        });
    }
    Ok(copied)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::{
        System::SystemServices::MK_LBUTTON,
        UI::Shell::{
            BHID_SFUIObject, DragQueryFileW, HDROP, IShellItem, SHCreateItemFromParsingName,
        },
    };
    use windows_core::HSTRING;
    #[test]
    fn windows_folder_copies_multiselect() -> Result<()> {
        unsafe { OleInitialize(None) }?;
        let _ole = Ole;
        let temp = tempfile::tempdir()?;
        let a = temp.path().join("文件 A.txt");
        let b = temp.path().join("文件 B.txt");
        fs::write(&a, "alpha")?;
        fs::write(&b, "beta")?;
        let j = Job {
            password: "",
            stop: &AtomicBool::new(false),
            progress: &|_| {},
        };
        let archive = j.pack(&crate::archive::Pack {
            inputs: vec![a, b],
            output: temp.path().join("多选.zip"),
            format: "zip".into(),
            method: "Deflate".into(),
            level: 5,
            hide: false,
        })?;
        let ready = Prepared::default();
        let obj = data_object(0, ready.clone(), Arc::new(AtomicBool::new(false)));
        let fmt = format(CF_HDROP.0);
        let target = tempfile::tempdir()?;
        unsafe {
            obj.QueryGetData(&fmt).ok()?;
            assert!(obj.QueryGetData(&format(CF_TEXT.0)).is_err());
            let enumerator = obj.EnumFormatEtc(DATADIR_GET.0 as u32)?;
            let mut formats = [FORMATETC::default(); 2];
            enumerator.Next(&mut formats, None).ok()?;
            assert_eq!(formats[0].cfFormat, CF_HDROP.0);
            let batch = prepare(
                &archive,
                &["文件 A.txt".into(), "文件 B.txt".into()],
                "",
                &AtomicBool::new(false),
            )?;
            let _ = ready.set(Ok(batch));
            let mut medium = obj.GetData(&fmt)?;
            let count = DragQueryFileW(HDROP(medium.u.hGlobal.0), u32::MAX, None);
            ReleaseStgMedium(&mut medium);
            assert_eq!(count, 2);
            let folder: IShellItem =
                SHCreateItemFromParsingName(&HSTRING::from(target.path()), None)?;
            let dest: IDropTarget = folder.BindToHandler(None, &BHID_SFUIObject)?;
            let mut effect = DROPEFFECT_COPY;
            dest.DragEnter(&obj, MK_LBUTTON, POINTL::default(), &mut effect)?;
            assert_eq!(effect, DROPEFFECT_COPY);
            dest.Drop(&obj, Default::default(), POINTL::default(), &mut effect)?;
        }
        for _ in 0..100 {
            if target.path().join("文件 B.txt").exists() {
                break;
            }
            thread::sleep(Duration::from_millis(30));
        }
        assert_eq!(
            fs::read_to_string(target.path().join("文件 A.txt"))?,
            "alpha"
        );
        assert_eq!(
            fs::read_to_string(target.path().join("文件 B.txt"))?,
            "beta"
        );
        assert!(archive.is_file());
        Ok(())
    }
}
