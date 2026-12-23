#![windows_subsystem = "windows"]
mod archive;
mod components;
mod document;
mod drag_out;
mod formats;
mod system;
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};
use tao::{
    dpi::{LogicalSize, PhysicalPosition},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    platform::windows::{IconExtWindows, WindowBuilderExtWindows, WindowExtWindows},
    window::{Icon, ResizeDirection, Window, WindowBuilder},
};
use wry::{DragDropEvent, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows};

fn main() {
    let mut args = env::args().skip(1).collect::<Vec<_>>();
    let mut mode = args
        .first()
        .filter(|s| s.starts_with("--"))
        .cloned()
        .unwrap_or_default();
    if !mode.is_empty() {
        args.remove(0);
    }
    if matches!(mode.as_str(), "--add-stdin" | "--separate-stdin") {
        use std::io::BufRead;
        let Ok(list) = std::io::stdin()
            .lock()
            .lines()
            .collect::<std::io::Result<Vec<_>>>()
        else {
            return;
        };
        if list.is_empty() || list.iter().any(|s| !Path::new(s).is_absolute()) {
            return;
        }
        args = list;
        mode.truncate(mode.len() - "-stdin".len());
    }
    let r = match mode.as_str() {
        "--smart" | "--smart-delete" => {
            background_extract(&args, mode == "--smart-delete", system::ask_password)
        }
        // Ignore legacy startup shortcuts without opening a window.
        "--silent" => return,
        "--register" => system::integrate(true),
        "--uninstall-owned" => system::uninstall_owned(),
        "--unregister" => system::integrate(false),
        _ => run(mode, args),
    };
    if let Err(e) = r {
        if let Ok(dir) = system::data() {
            let _ = fs::write(dir.join("last-error.txt"), format!("{e:#}"));
        }
        if mode_is_visible() {
            rfd::MessageDialog::new()
                .set_title("GlassZip")
                .set_description(format!("{e:#}"))
                .set_level(rfd::MessageLevel::Error)
                .show();
        }
        std::process::exit(1);
    }
}
fn mode_is_visible() -> bool {
    !matches!(
        env::args().nth(1).as_deref(),
        Some("--smart" | "--smart-delete" | "--register" | "--unregister" | "--uninstall-owned")
    )
}

// Explorer and custom commands share this entry point. Never start Tao,
// WebView2 or the glass renderer for a background job.
fn background_extract(
    args: &[String],
    delete: bool,
    mut prompt: impl FnMut(&Path, bool, bool) -> Result<Option<String>>,
) -> Result<()> {
    let [arg] = args else {
        bail!("智能解压仅支持单个压缩包")
    };
    ensure!(!arg.is_empty(), "未指定压缩包");
    let path = std::path::absolute(arg)?;
    let stop = AtomicBool::new(false);
    let mut password = String::new();
    loop {
        let job = archive::Job {
            stop: &stop,
            progress: &|_| {},
            password: &password,
        };
        match job.smart(&path, None, delete) {
            Ok(_) => return Ok(()),
            Err(e) if e.is::<archive::PasswordRequired>() => {
                password = prompt(&path, !password.is_empty(), delete)?.context("已取消解压")?;
            }
            Err(e) => return Err(e).with_context(|| format!("智能解压失败：{}", path.display())),
        }
    }
}

fn html() -> String {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let icons: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/format_icons.rs"));
    let icons = icons
        .iter()
        .map(|(ext, png)| (ext, STANDARD.encode(png)))
        .collect::<std::collections::BTreeMap<_, _>>();
    include_str!("../ui/index.html")
        .replace("APP_VERSION", env!("CARGO_PKG_VERSION"))
        .replace("/*STYLE*/", include_str!("../ui/app.css"))
        .replace("<!--FOLDER-->", include_str!("../assets/folder.svg"))
        .replace(
            "LOGO_PNG",
            &base64::Engine::encode(
                &base64::engine::general_purpose::STANDARD,
                include_bytes!("../assets/app.png"),
            ),
        )
        .replace("/*SCRIPT*/", include_str!("../ui/app.js"))
        .replace(
            "DIR_PNG",
            &STANDARD.encode(include_bytes!("../assets/directory.png")),
        )
        .replace(
            "/*FORMAT_ICONS*/ {}",
            &serde_json::to_string(&icons).unwrap(),
        )
}
#[derive(Debug)]
enum Message {
    Request(Value),
    Reply(Value),
    Drop(Vec<PathBuf>),
    Progress(u8),
    Done(Value),
}
fn get<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
fn send(web: &WebView, v: Value) {
    let _ = web.evaluate_script(&format!("window.receive?.({v})"));
}
fn fail(e: anyhow::Error) -> Value {
    json!({"type":"error","message":format!("{e:#}")})
}
fn glass(hwnd: isize, v: &Value) {
    let dark = match get(v, "theme") {
        "dark" => true,
        "light" => false,
        _ => system::dark(),
    };
    unsafe {
        let attr = i32::from(dark);
        windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
            hwnd as _,
            20,
            (&attr as *const i32).cast(),
            4,
        );
    }
    if v["glass"] == false {
        rf_glass::detach(hwnd);
        return;
    }
    let num = |key: &str, default: f32| v[key].as_f64().map(|n| n as f32).unwrap_or(default);
    rf_glass::set_look(
        rf_glass::LookParams {
            frost: num("frost", 62.),
            refraction: num("refraction", 67.),
            saturation: num("saturation", 58.),
            tint: num("tint", 55.),
        }
        .clamped(),
    );
    if !matches!(
        rf_glass::state(hwnd),
        rf_glass::GlassState::Running | rf_glass::GlassState::Starting
    ) {
        rf_glass::attach(hwnd, dark);
    } else {
        rf_glass::set_dark(hwnd, dark);
    }
}
fn status(hwnd: isize) -> Value {
    use rf_glass::GlassState::*;
    let s = match rf_glass::state(hwnd) {
        Running => "running",
        Starting => "starting",
        Failed(_) => "failed",
        Off => "off",
    };
    json!({"type":"glass","state":s,"dark":system::dark(),"mode":format!("{:?}",rf_glass::capture_mode())})
}
fn work(v: &Value, stop: &AtomicBool, proxy: &EventLoopProxy<Message>) -> Result<Value> {
    let sender = std::sync::Mutex::new(proxy.clone());
    let progress = |n| {
        if let Ok(p) = sender.lock() {
            let _ = p.send_event(Message::Progress(n));
        }
    };
    let job = archive::Job {
        stop,
        progress: &progress,
        password: get(v, "password"),
    };
    let path = Path::new(get(v, "path"));
    match get(v, "op") {
        "list" => {
            let entries = job.list(path)?;
            let path = archive::Job::first_volume(path);
            Ok(json!({"type":"list","path":path,"entries":entries,"bytes":path.metadata()?.len()}))
        }
        "preview" => {
            let item = get(v, "item");
            if v["text"] == true {
                let (content, encoding) = job.text_preview(path, item)?;
                return Ok(
                    json!({"type":"preview","content":content,"encoding":encoding,"item":item}),
                );
            }
            let (data, width, height) = job.preview(path, item)?;
            Ok(json!({"type":"preview","data":data,"item":item,"w":width,"h":height}))
        }
        "pack" => {
            let out = job.pack(&serde_json::from_value(v.clone())?)?;
            Ok(json!({"type":"saved","path":out,"packed":true}))
        }
        "extract" => {
            let items = serde_json::from_value::<Vec<String>>(v["items"].clone())?;
            let folder = v["folder"].as_str().map(Path::new);
            let delete = v["delete"] == true;
            let out = if delete || v["separate"] == true {
                ensure!(
                    items.is_empty() && !(delete && v["separate"] == true),
                    "此操作仅支持整包解压"
                );
                job.smart(path, folder, delete)?
            } else {
                job.extract(path, folder, &items)?
            };
            Ok(json!({"type":"saved","path":out,"packed":false,"deleted":delete}))
        }
        _ => bail!("未知任务"),
    }
}
fn read_json(path: PathBuf) -> Value {
    fs::read(path)
        .ok()
        .and_then(|s| serde_json::from_slice(&s).ok())
        .unwrap_or(Value::Null)
}
fn recent() -> Result<Value> {
    let mut items = read_json(system::data()?.join("recent.json"));
    if let Some(list) = items.as_array_mut() {
        list.retain(|v| v["path"].as_str().is_some_and(|s| Path::new(s).is_file()));
    }
    Ok(items)
}
fn remember(v: &Value) -> Result<Value> {
    let mut list = recent()?.as_array().cloned().unwrap_or_default();
    let path = get(v, "path");
    if path.is_empty() {
        list.clear();
    } else {
        list.retain(|old| get(old, "path") != path);
        if v["remove"] != true {
            list.insert(0, json!({"path":path,"bytes":v["bytes"],"time":v["time"]}));
        }
    }
    list.truncate(12);
    fs::write(
        system::data()?.join("recent.json"),
        serde_json::to_vec(&list)?,
    )?;
    Ok(json!({"type":"recent","items":list}))
}
fn dialog(win: &Window, v: &Value) -> Value {
    let dialog = rfd::FileDialog::new().set_parent(win);
    let kind = get(v, "kind");
    let files = match kind {
        "open" => dialog
            .set_title("打开压缩包")
            .add_filter("压缩包及首卷", &[archive::EXT, &["001"]].concat())
            .add_filter("所有文件", &["*"])
            .pick_files(),
        "files" => dialog.set_title("选择待压缩文件").pick_files(),
        "dir" => dialog.set_title("选择待压缩文件夹").pick_folders(),
        "output" => {
            let p = Path::new(get(v, "path"));
            let ext = get(v, "format");
            dialog
                .set_directory(p.parent().unwrap_or(Path::new("")))
                .set_file_name(p.file_name().unwrap_or_default().to_string_lossy())
                .add_filter("压缩包", &[ext])
                .save_file()
                .map(|p| vec![p])
        }
        _ => dialog
            .set_title(if kind == "batchDest" {
                "分别解压到…"
            } else {
                "解压到…"
            })
            .set_directory(Path::new(get(v, "path")).parent().unwrap_or(Path::new("")))
            .pick_folder()
            .map(|p| vec![p]),
    };
    json!({"type":"dialog","kind":kind,"files":files})
}
fn action(win: &Window, v: &Value) -> Result<Value> {
    let hwnd = win.hwnd();
    match get(v, "op") {
        "drag" => {
            let _ = win.drag_window();
        }
        "min" => win.set_minimized(true),
        "max" => win.set_maximized(!win.is_maximized()),
        "resize" => {
            use ResizeDirection::*;
            let dir = match get(v, "dir") {
                "n" => North,
                "s" => South,
                "w" => West,
                "e" => East,
                "ne" => NorthEast,
                "nw" => NorthWest,
                "sw" => SouthWest,
                _ => SouthEast,
            };
            let _ = win.drag_resize_window(dir);
        }
        "dialog" => return Ok(dialog(win, v)),
        "group" => {
            let paths: Vec<PathBuf> = serde_json::from_value(v["paths"].clone())?;
            ensure!(!paths.is_empty(), "请先选择压缩包");
            return Ok(json!({"type":"group","paths":archive::distinct(paths)}));
        }
        "settings" => {
            let prefs = &v["prefs"];
            glass(hwnd, prefs);
            if v["save"] == true {
                fs::write(
                    system::data()?.join("look.json"),
                    serde_json::to_vec(prefs)?,
                )?;
            }
        }
        "state" => return Ok(status(hwnd)),
        "recent" => return remember(v),
        "shell" => {
            system::integrate(v["enabled"] == true)?;
            return Ok(json!({"type":"integration","shell":system::registered()}));
        }
        "defaults" => {
            if !system::registered() {
                system::integrate(true)?;
            }
            system::defaults()?;
            return Ok(json!({"type":"integration","shell":system::registered()}));
        }
        "reveal" => {
            let path = Path::new(get(v, "path"));
            let dir = if path.is_dir() {
                path
            } else {
                path.parent().context("无效路径")?
            };
            ensure!(dir.is_absolute() && dir.is_dir(), "找不到目标文件夹");
            Command::new("explorer.exe").arg(dir).spawn()?;
        }
        _ => {}
    }
    Ok(Value::Null)
}

// Let the desktop compositor prepare both layers without exposing an empty WebView.
fn cloak(hwnd: isize, enabled: bool) -> bool {
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};
    let flag = i32::from(enabled);
    unsafe {
        DwmSetWindowAttribute(
            hwnd as _,
            DWMWA_CLOAK as u32,
            (&flag as *const i32).cast(),
            4,
        ) >= 0
    }
}

fn run(mode: String, args: Vec<String>) -> Result<()> {
    let data = system::data()?;
    let prefs = read_json(data.join("look.json"));
    let event_loop = EventLoopBuilder::<Message>::with_user_event().build();
    let (mut width, mut height): (f64, f64) = (1000., 714.);
    let mut builder = WindowBuilder::new()
        .with_title("GlassZip")
        .with_decorations(false)
        .with_transparent(true)
        .with_no_redirection_bitmap(true)
        .with_drag_and_drop(false)
        .with_visible(false)
        .with_window_icon(Icon::from_resource(1, None).ok())
        .with_min_inner_size(LogicalSize::new(700., 510.));
    if let Some(m) = event_loop.primary_monitor() {
        let s = m.scale_factor();
        let size = m.size().to_logical::<f64>(s);
        width = width.min(size.width - 40.);
        height = height.min(size.height - 80.);
        let p = m.position();
        builder = builder.with_position(PhysicalPosition::new(
            p.x + ((size.width - width) * s / 2.) as i32,
            p.y + ((size.height - height) * s / 2.) as i32 - 12,
        ));
    }
    let win = builder
        .with_inner_size(LogicalSize::new(width, height))
        .build(&event_loop)?;
    let hwnd = win.hwnd();
    unsafe {
        let corner = 2u32;
        windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
            hwnd as _,
            33,
            (&corner as *const u32).cast(),
            4,
        );
    }
    let cloaked = cloak(hwnd, true);
    if cloaked {
        rf_glass::set_opening(hwnd, true);
        win.set_visible(true);
    }
    glass(hwnd, &prefs);
    let proxy = event_loop.create_proxy();
    // A double-click can read the directory while WebView2 starts. Only reuse
    // this job for the initial, password-free list of the very same path.
    let mut preload = if mode.is_empty() && args.len() == 1 {
        let request = json!({"op":"list","path":args[0],"password":""});
        let job = request.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let token = stop.clone();
        let tx = proxy.clone();
        Some((
            request,
            stop,
            thread::spawn(move || work(&job, &token, &tx)),
        ))
    } else {
        None
    };
    let ipc = proxy.clone();
    let drag = proxy.clone();
    thread::spawn(drag_out::sweep);
    let outgoing = std::rc::Rc::new(std::cell::Cell::new(false));
    let suppress_drop = outgoing.clone();
    let mut ctx = WebContext::new(Some(system::web_cache()?));
    let first_navigation = std::cell::Cell::new(true);
    let web = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_transparent(true)
        .with_html(html())
        .with_navigation_handler(move |url| {
            url == "about:blank"
                || (url.starts_with("data:text/html") && first_navigation.replace(false))
        })
        .with_browser_accelerator_keys(false)
        .with_default_context_menus(false)
        .with_general_autofill_enabled(false)
        .with_hotkeys_zoom(false)
        .with_drag_drop_handler(move |event| {
            if suppress_drop.get() {
                return false;
            }
            let m = match event {
                DragDropEvent::Drop { paths, .. } => Message::Drop(paths),
                DragDropEvent::Enter { .. } => Message::Reply(json!({"type":"drag","on":true})),
                DragDropEvent::Leave => Message::Reply(json!({"type":"drag","on":false})),
                _ => return true,
            };
            let _ = drag.send_event(m);
            true
        })
        .with_ipc_handler(move |req| {
            if let Ok(v) = serde_json::from_str(req.body()) {
                let _ = ipc.send_event(Message::Request(v));
            }
        })
        .build(&win)?;
    let mut active: Option<Arc<AtomicBool>> = None;
    // Serialize decoding so fast scrolling cannot start many large decodes at once.
    let (requests, inbox) = std::sync::mpsc::channel::<(Value, Arc<AtomicBool>)>();
    let tx = proxy.clone();
    thread::spawn(move || {
        for (v, stop) in inbox {
            if stop.load(Ordering::Relaxed) {
                continue;
            }
            let job = archive::Job {
                stop: &stop,
                progress: &|_| {},
                password: get(&v, "password"),
            };
            let data = job
                .thumbnail(Path::new(get(&v, "path")), get(&v, "item"))
                .ok();
            if !stop.load(Ordering::Relaxed) {
                let _ = tx.send_event(Message::Reply(
                    json!({"type":"thumbnail","id":v["id"],"data":data}),
                ));
            }
        }
    });
    let mut thumbnail: Option<Arc<AtomicBool>> = None;
    let mut updating = false;
    let mut closing = false;
    let mut ready = false;
    let mut opening = true;
    let mut pending_dialog = None;
    let handler = move |event: Event<'_, Message>,
                        _: &tao::event_loop::EventLoopWindowTarget<Message>,
                        flow: &mut ControlFlow| {
        *flow = ControlFlow::Wait;
        let msg = match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => Message::Request(json!({"op":"close"})),
            Event::UserEvent(m) => m,
            _ => return,
        };
        match msg {
            Message::Request(v) => {
                let op = get(&v, "op");
                if matches!(
                    op,
                    "close"
                        | "dragOut"
                        | "list"
                        | "pack"
                        | "extract"
                        | "preview"
                        | "thumbnail"
                        | "stopThumbnail"
                ) && let Some(stop) = thumbnail.take()
                {
                    stop.store(true, Ordering::Relaxed);
                }
                match op {
                    "components" | "checkVersions" | "upgrade" | "restoreEngine" => {
                        if updating {
                            return;
                        }
                        let auto = v["automatic"] == true;
                        if auto && !components::due() {
                            return;
                        }
                        updating = true;
                        let tx = proxy.clone();
                        thread::spawn(move || {
                            let op = get(&v, "op");
                            let result = match op {
                                "upgrade" | "restoreEngine" => components::update(
                                    get(&v, "id"),
                                    get(&v, "tag"),
                                    op == "restoreEngine",
                                ),
                                _ => components::status(op == "checkVersions"),
                            };
                            let mut reply = result.unwrap_or_else(
                                |err| json!({"type":"components","error":format!("{err:#}")}),
                            );
                            reply["automatic"] = json!(auto);
                            let _ = tx.send_event(Message::Reply(reply));
                        });
                    }
                    "dragOut" => {
                        if active.is_some() || outgoing.get() {
                            send(&web, json!({"type":"dragDone","copied":false}));
                            return;
                        }
                        outgoing.set(true);
                        let result = (|| -> Result<Value> {
                            let items = serde_json::from_value(v["items"].clone())?;
                            let copied = drag_out::start(
                                hwnd,
                                PathBuf::from(get(&v, "path")),
                                items,
                                get(&v, "password").to_string(),
                            )?;
                            Ok(json!({"type":"dragDone","copied":copied}))
                        })();
                        outgoing.set(false);
                        send(&web, result.unwrap_or_else(fail));
                    }
                    "thumbnail" => {
                        let stop = Arc::new(AtomicBool::new(false));
                        thumbnail = Some(stop.clone());
                        let _ = requests.send((v, stop));
                    }
                    "stopThumbnail" => {}

                    "ready" if !ready => {
                        ready = true;
                        // Reading recent.json is local. Do not stat paths on sleeping or offline drives.
                        let recent = read_json(data.join("recent.json"));
                        let backend = archive::ready();
                        send(
                            &web,
                            json!({"type":"init","mode":mode,"args":args,"prefs":prefs,
                        "engine":backend,"dark":system::dark(),"recent":recent,"glassStatus":status(hwnd),
                        "shell":system::registered()}),
                        );
                    }
                    "fonts" => {
                        let tx = proxy.clone();
                        thread::spawn(move || {
                            let _ = tx.send_event(Message::Reply(
                                json!({"type":"fonts","fonts":system::fonts()}),
                            ));
                        });
                    }
                    "dialog" if opening => pending_dialog = Some(v),
                    "present" if opening => {
                        opening = false;
                        if cloaked {
                            cloak(hwnd, false);
                            rf_glass::set_opening(hwnd, false);
                        } else {
                            win.set_visible(true);
                        }
                        rf_glass::shown(hwnd);
                        if let Some(request) = pending_dialog.take() {
                            send(&web, dialog(&win, &request));
                        }
                    }
                    "close" | "cancel" => {
                        closing = get(&v, "op") == "close";
                        if let Some(stop) = &active {
                            stop.store(true, Ordering::Relaxed);
                        } else if closing {
                            rf_glass::detach(hwnd);
                            *flow = ControlFlow::Exit;
                        }
                    }
                    "list" | "pack" | "extract" | "preview" => {
                        if active.is_some() {
                            return;
                        }
                        let (stop, pending) = match preload.take() {
                            Some((request, stop, handle)) if request == v => (stop, Some(handle)),
                            other => {
                                if let Some((_, token, _)) = other {
                                    token.store(true, Ordering::Relaxed);
                                }
                                (Arc::new(AtomicBool::new(false)), None)
                            }
                        };
                        active = Some(stop.clone());
                        let tx = proxy.clone();
                        thread::spawn(move || {
                            let reply = match pending {
                                Some(handle) => handle
                                    .join()
                                    .unwrap_or_else(|_| Err(anyhow::anyhow!("目录读取失败"))),
                                None => work(&v, &stop, &tx),
                            }
                            .unwrap_or_else(fail);
                            let _ = tx.send_event(Message::Done(reply));
                        });
                    }
                    _ => {
                        let result = action(&win, &v).unwrap_or_else(fail);
                        if !result.is_null() {
                            send(&web, result);
                        }
                    }
                }
            }
            Message::Reply(value) => {
                if value["type"] == "components" {
                    updating = false;
                }
                send(&web, value);
            }
            Message::Drop(paths) => send(&web, json!({"type":"drop","paths":paths})),
            Message::Progress(n) => send(&web, json!({"type":"progress","value":n})),
            Message::Done(value) => {
                active = None;
                if closing {
                    rf_glass::detach(hwnd);
                    *flow = ControlFlow::Exit;
                } else {
                    send(&web, value);
                }
            }
        }
    };
    event_loop.run(handler)
}

#[test]
fn browser_assets_are_embedded() {
    let page = html();
    for token in [
        "DIR_PNG",
        "LOGO_PNG",
        "APP_VERSION",
        "/*FORMAT_ICONS*/",
        "/*SCRIPT*/",
    ] {
        assert!(!page.contains(token), "unresolved resource: {token}");
    }
    assert!(page.contains("folderIcon.src = 'data:image/png;base64,iVBOR"));
}
