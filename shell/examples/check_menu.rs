//! Native smoke test of registered COM classes with a real Shell item array.
use glasszip_shell::{ADD, ROOT, SEPARATE, selection};
use windows::Win32::{System::Com::*, UI::Shell::*};
use windows_core::{HSTRING, Result};
fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let mode = args.next().expect("classic, modern or invoke");
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        {
            let mut pidls = vec![];
            let mut paths = vec![];
            for s in args {
                let mut pidl = std::ptr::null_mut();
                SHParseDisplayName(&HSTRING::from(&s), None, &mut pidl, 0, None)?;
                pidls.push(pidl.cast_const());
                paths.push(s);
            }
            let items = SHCreateShellItemArrayFromIDLists(&pidls)?;
            for p in pidls {
                CoTaskMemFree(Some(p.cast()));
            }
            let selected = selection(&items)?;
            assert_eq!(selected, paths);
            let is_classic = mode.starts_with("classic");
            let id = if mode == "classic-separate" {
                SEPARATE
            } else if is_classic {
                ADD
            } else {
                ROOT
            };
            let ctx = if is_classic {
                CLSCTX_INPROC_SERVER
            } else {
                CLSCTX_LOCAL_SERVER
            };
            let menu: IExplorerCommand = CoCreateInstance(&id, None, ctx)?;
            let icon = menu.GetIcon(&items)?;
            println!("Shell executable: {}", icon.to_string().unwrap());
            CoTaskMemFree(Some(icon.0.cast()));
            let title = |c: &IExplorerCommand| -> Result<String> {
                let p = c.GetTitle(&items)?;
                let s = p.to_string().unwrap();
                CoTaskMemFree(Some(p.0.cast()));
                Ok(s)
            };
            println!(
                "{} [{}] with {} items",
                title(&menu)?,
                menu.GetState(&items, false)?,
                selected.len()
            );
            let mut add = menu.clone();
            if !is_classic {
                let cmds = menu.EnumSubCommands()?;
                let mut children = [None, None, None, None, None];
                let mut count = 0;
                cmds.Next(&mut children, Some(&mut count)).ok()?;
                assert_eq!(count, 5);
                for c in children.into_iter().flatten() {
                    println!("  {} [{}]", title(&c)?, c.GetState(&items, false)?);
                    if c.GetCanonicalName()? == ADD {
                        add = c;
                    } else if mode == "test-smart" && title(&c)? == "智能解压" {
                        c.Invoke(&items, None)?;
                    }
                }
            }
            if mode.ends_with("invoke") {
                add.Invoke(&items, None)?
            }
        }
        CoUninitialize();
    }
    Ok(())
}
