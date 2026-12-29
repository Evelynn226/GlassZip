#![windows_subsystem = "windows"]
mod archive;
mod components;
mod document;
mod drag_out;
mod fonts;
mod formats;
mod system;
mod update;
mod vault;
use anyhow::{Context, Result, bail, ensure};
use gpui::{
    App, Bounds, Context as Cx, Div, ExternalPaths, FocusHandle, ImageFrame, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit, RenderImage, Window,
    WindowBackgroundAppearance, WindowBounds, WindowOptions, div, img, prelude::*, px, rgb, rgba,
    size,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use serde_json::{Value, json};
use std::{
    collections::{BTreeSet, HashMap},
    time::{Duration, Instant},
};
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
mod controls;
mod input;
mod jobs;
mod look;
mod model;
mod panels;
mod picker;
mod view;
use jobs::*;
use model::*;
use view::*;
type Pic = Arc<RenderImage>;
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
        "--smart" | "--smart-delete" if args.len() != 1 || args[0].is_empty() => {
            Err(anyhow::anyhow!("智能解压仅支持单个压缩包"))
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
            let msg = format!("{e:#}\0").encode_utf16().collect::<Vec<_>>();
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
                    std::ptr::null_mut(),
                    msg.as_ptr(),
                    windows_sys::w!("GlassZip"),
                    0x10,
                );
            }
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

fn get<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
fn read_json(path: PathBuf) -> Value {
    fs::read(path)
        .ok()
        .and_then(|s| serde_json::from_slice(&s).ok())
        .unwrap_or(Value::Null)
}
fn remember(v: &Value) -> Result<Value> {
    // An offline network share in history must never stall opening a local archive.
    let mut list = read_json(system::data()?.join("recent.json"))
        .as_array()
        .cloned()
        .unwrap_or_default();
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
#[derive(Default)]
struct Ui {
    w: f32,
    h: f32,
    layout: Layout,
    hits: Vec<Hit>,
    hover: String,
    point: [f32; 2],
    drag: Option<Hit>,
    origin: [f32; 2],
    initial: [f32; 2],
    original: BTreeSet<usize>,
    box_rect: Option<Rect>,
    panel: &'static str,
    menu: String,
    menu_at: [f32; 2],
    menu_skip: usize,
    scroll: f32,
    limit: f32,
    note: Option<(String, Instant)>,
    time: Option<Instant>,
    tips: Option<Instant>,
    sprites: HashMap<String, Pic>,
    max: bool,
    live: bool,
    painted: Option<(bool, &'static str)>,
    revealed: bool,
    fade_in: Option<Instant>,
}
impl Ui {
    fn hit(&self, p: [f32; 2]) -> Hit {
        self.hits
            .iter()
            .rev()
            .find(|hit| inside(hit.rect, p))
            .cloned()
            .unwrap_or_default()
    }
}
struct ZipApp {
    hwnd: isize,
    focus: FocusHandle,
    tx: Sender,
    ui: Ui,
    prefs: Value,
    dark: bool,
    registered: bool,
    ready: bool,
    fonts: fonts::Picker,
    recent: Vec<Value>,
    browser: Browser,
    parents: Vec<Browser>,
    layers: Vec<tempfile::TempDir>,
    preview: Preview,
    form: Form,
    batch: Batch,
    compact: bool,
    closing: bool,
    quit_after: bool,
    exit_code: i32,
    progress: u8,
    active: Option<Arc<AtomicBool>>,
    pending: Value,
    generation: u64,
    loading: Option<Arc<AtomicBool>>,
    cache: HashMap<String, Option<Pic>>,
    update: update::Status,
    announce: bool,
    problem: String,
    after: &'static str,
    result: (String, String, bool),
    picker: picker::Picker,
    ticket: u64,
    editor: input::Editor,
}
impl ZipApp {
    fn grid(&self) -> bool {
        self.prefs["gridView"] == true
    }
    fn tile(&self) -> f32 {
        number(&self.prefs, "tileSize").clamp(72., 264.)
    }
    fn close(&mut self) {
        if self.closing {
            return;
        }
        self.closing = true;
        look::cloak(self.hwnd, true);
        self.stop_thumb();
        if let Some(stop) = &self.active {
            stop.store(true, Ordering::Relaxed)
        } else {
            let _ = self.tx.try_send(Msg::Exit);
        }
    }
    fn history(&mut self, v: Value) {
        if self.prefs["showRecent"] == false {
            return;
        }
        match remember(&v) {
            Ok(v) => self.recent = v["items"].as_array().cloned().unwrap_or_default(),
            Err(e) => self.note(format!("最近记录未保存：{e}")),
        }
    }
    fn note(&mut self, msg: impl Into<String>) {
        self.ui.note = Some((msg.into(), Instant::now()))
    }
    fn error(&mut self, msg: String) {
        if self.compact
            && let Ok(dir) = system::data()
        {
            let _ = fs::write(dir.join("last-error.txt"), &msg);
        }
        self.problem = msg;
        self.panel("error")
    }
    fn panel(&mut self, name: &'static str) {
        self.editor = Default::default();
        self.ui.drag = None;
        self.ui.box_rect = None;
        self.ui.menu.clear();
        self.ui.panel = name;
        self.ui.scroll = 0.;
        self.ui.hover.clear()
    }
    fn save(&mut self) {
        if let Err(e) = system::data().and_then(|p| {
            Ok(fs::write(
                p.join("look.json"),
                serde_json::to_vec(&self.prefs)?,
            )?)
        }) {
            self.note(format!("设置未保存：{e}"))
        }
    }
    fn apply(&mut self) {
        self.dark = dark(&self.prefs);
        look::look(self.hwnd, &self.prefs, self.ui.max);
        self.save()
    }
    fn receive(&mut self, msg: Msg, w: &mut Window, cx: &mut Cx<Self>) {
        if self.closing && !matches!(msg, Msg::Exit | Msg::Done(..)) {
            return;
        }
        match msg {
            Msg::Exit => {
                self.layers.clear();
                rf_glass::set_opening(self.hwnd, false);
                rf_glass::detach(self.hwnd);
                w.remove_window();
                cx.quit();
                if self.exit_code != 0 {
                    std::process::exit(self.exit_code)
                }
                return;
            }
            Msg::Begin(mode, args) => {
                if self.prefs["autoUpdateCheck"] == true && mode.is_empty() {
                    if let Some(status) = update::cached() {
                        self.update = status
                    } else {
                        self.check_update(true)
                    }
                }
                match mode.as_str() {
                    "--add" => self.pack(args),
                    "--smart" | "--smart-delete" => {
                        let request = json!({
                            "op": "extract", "path": args[0], "items": [],
                            "command": true, "smart": true, "delete": mode == "--smart-delete"
                        });
                        self.submit(request)
                    }
                    "--extract" | "--separate" if !args.is_empty() => {
                        self.batch.paths = args;
                        self.pick(if mode == "--extract" { "dest" } else { "batch" })
                    }
                    _ => self.choose(args),
                }
            }
            Msg::Scanned(id, result) => {
                if id != self.ticket || self.ui.panel != "picker" {
                    return;
                }
                self.picker.loading = false;
                match result {
                    Ok(entries) => self.picker.entries = entries,
                    Err(err) => self.picker.error = format!("{err:#}"),
                }
            }
            Msg::Progress(n) => self.progress = n,
            Msg::Done(r, warn) => self.done(r, warn, w, cx),
            Msg::Thumb(g, k, p) => {
                if self.generation != g {
                    return;
                }
                self.loading = None;
                self.cache.insert(k, p);
            }
            Msg::Drag(r) => match r {
                Ok(copied) => {
                    if copied {
                        self.note("已复制到目标位置")
                    }
                    self.pending = Value::Null
                }
                Err(e) if needs_pass(&e) => {
                    self.browser.secret.clear();
                    let v = std::mem::take(&mut self.pending);
                    self.prompt(v)
                }
                Err(e) => {
                    self.pending = Value::Null;
                    self.error(format!("{e:#}"))
                }
            },
            Msg::Update(status, auto) => {
                self.announce = matches!(status, update::Status::Available(_))
                    && (!auto || self.prefs["autoUpdateCheck"] == true)
                    && self.ui.panel != "versions";
                self.update = status;
            }
            Msg::Tick => {
                let mut redraw = false;
                if self
                    .form
                    .delete_confirm
                    .is_some_and(|(_, t)| t.elapsed() >= Duration::from_millis(3500))
                {
                    self.form.delete_confirm = None;
                    redraw = true
                }
                if self
                    .ui
                    .note
                    .as_ref()
                    .is_some_and(|(_, t)| t.elapsed().as_secs() >= 4)
                {
                    self.ui.note = None;
                    redraw = true
                }
                if self.ui.time.is_none_or(|t| t.elapsed().as_secs() >= 2) {
                    self.ui.time = Some(Instant::now());
                    if env::var_os("GLASSZIP_DIAGNOSTICS").is_some()
                        && let Ok(dir) = system::data()
                    {
                        let _ = fs::write(
                            dir.join("render-state.txt"),
                            format!(
                                "{:?} {:?} {} active={} panel={} rows={} selected={} thumbs={} size={:?}",
                                rf_glass::state(self.hwnd),
                                rf_glass::capture_mode(),
                                rf_glass::present_seq(self.hwnd),
                                w.is_window_active(),
                                self.ui.panel,
                                self.browser.rows.len(),
                                self.browser.selected.len(),
                                self.cache.len(),
                                w.viewport_size()
                            ),
                        );
                    }
                    if self.dark != dark(&self.prefs) {
                        self.dark = dark(&self.prefs);
                        look::look(self.hwnd, &self.prefs, self.ui.max);
                        redraw = true
                    }
                }
                let live = rf_glass::state(self.hwnd) == rf_glass::GlassState::Running;
                if self.ui.revealed && self.ui.live != live {
                    // A late first frame (e.g. after uncovering the window) should
                    // ease in from the opaque fallback instead of popping into view.
                    self.ui.fade_in = live.then(Instant::now);
                    self.ui.live = live;
                    redraw = true
                }
                if self.ui.box_rect.is_some() {
                    self.marquee(true);
                    redraw = true
                }
                if self
                    .ui
                    .tips
                    .is_some_and(|t| (480..570).contains(&t.elapsed().as_millis()))
                {
                    redraw = true
                }
                if !redraw && (self.active.is_none() || self.ui.panel == "opening") {
                    return;
                }
            }
        }
        if self.compact && !self.closing {
            let height = match self.ui.panel {
                "password" => 342.,
                "error" => 306.,
                _ => 200.,
            };
            if (f32::from(w.viewport_size().height) - height).abs() > 1. {
                w.resize(size(px(440.), px(height)))
            }
        }
        cx.notify()
    }
}
fn run(mode: String, args: Vec<String>) -> Result<()> {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let data = system::data()?;
    let compact = matches!(mode.as_str(), "--smart" | "--smart-delete");
    let mut prefs = defaults();
    if let Some(saved) = read_json(data.join("look.json")).as_object() {
        for (k, v) in saved {
            if prefs
                .get(k)
                .is_some_and(|d| std::mem::discriminant(d) == std::mem::discriminant(v))
            {
                prefs[k] = v.clone()
            }
        }
    }
    let recent = if compact || prefs["showRecent"] == false {
        vec![]
    } else {
        read_json(data.join("recent.json"))
            .as_array()
            .cloned()
            .unwrap_or_default()
    };
    let args = args
        .into_iter()
        .map(|s| {
            if s.is_empty() {
                s
            } else {
                std::path::absolute(&s).map_or(s, |p| p.to_string_lossy().into_owned())
            }
        })
        .collect::<Vec<_>>();
    let error_file = data.join("last-error.txt");
    std::panic::set_hook(Box::new(move |p| {
        let _ = fs::write(&error_file, format!("GlassZip\n{p}"));
    }));
    thread::spawn(drag_out::sweep);
    gpui_platform::application().run(move |cx: &mut App| {
        let (width, height) = if compact { (440., 200.) } else { (1000., 714.) };
        let bounds = Bounds::centered(None, size(px(width), px(height)), cx);
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(if compact {
                size(px(400.), px(180.))
            } else {
                size(px(740.), px(536.))
            }),
            titlebar: None,
            is_resizable: !compact,
            window_background: WindowBackgroundAppearance::Transparent,
            ..Default::default()
        };
        let result = cx.open_window(opts, move |w, cx| {
            w.set_window_title("GlassZip");
            let RawWindowHandle::Win32(handle) =
                HasWindowHandle::window_handle(&*w).unwrap().as_raw()
            else {
                unreachable!()
            };
            let hwnd = handle.hwnd.get();
            look::cloak(hwnd, true);
            unsafe {
                let module =
                    windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null());
                let icon = LoadIconW(module, std::ptr::without_provenance::<u16>(1));
                if !icon.is_null() {
                    for which in [ICON_BIG, ICON_SMALL] {
                        SendMessageW(hwnd as _, WM_SETICON, which as _, icon as _);
                    }
                }
            }
            rf_glass::set_opening(hwnd, true);
            look::look(hwnd, &prefs, w.is_maximized());
            let (tx, rx) = async_channel::unbounded();
            let timer = tx.clone();
            thread::spawn(move || {
                loop {
                    thread::sleep(Duration::from_millis(75));
                    if timer.try_send(Msg::Tick).is_err() {
                        break;
                    }
                }
            });
            cx.new(|cx: &mut Cx<ZipApp>| {
                let focus = cx.focus_handle();
                w.focus(&focus, cx);
                let weak = cx.weak_entity();
                w.on_window_should_close(cx, move |_, cx| {
                    let _ = weak.update(cx, |a, _| a.close());
                    false
                });
                cx.observe_window_activation(w, |a, w, cx| {
                    if !w.is_window_active() {
                        a.ui.drag = None;
                        a.ui.box_rect = None;
                        a.close_menu();
                        cx.notify()
                    }
                })
                .detach();
                cx.spawn_in(w, async move |this, cx| {
                    while let Ok(msg) = rx.recv().await {
                        if this
                            .update_in(cx, |a, w, cx| a.receive(msg, w, cx))
                            .is_err()
                        {
                            break;
                        }
                    }
                })
                .detach();
                let quit_after = !mode.is_empty();
                let initial_open = mode.is_empty() && args.len() == 1;
                let start = tx.clone();
                let _ = start.try_send(Msg::Begin(mode, args));
                ZipApp {
                    hwnd,
                    focus,
                    tx,
                    ui: Ui {
                        panel: if initial_open { "opening" } else { "" },
                        ..Default::default()
                    },
                    dark: dark(&prefs),
                    prefs,
                    registered: system::registered(),
                    ready: archive::ready(),
                    fonts: Default::default(),
                    recent,
                    browser: Browser::default(),
                    parents: Vec::new(),
                    layers: Vec::new(),
                    preview: Preview::default(),
                    form: Form::default(),
                    batch: Batch::default(),
                    compact,
                    closing: false,
                    quit_after,
                    exit_code: i32::from(compact),
                    progress: 0,
                    active: None,
                    pending: Value::Null,
                    generation: 0,
                    loading: None,
                    cache: HashMap::new(),
                    update: update::Status::Idle,
                    announce: false,
                    problem: String::new(),
                    after: "",
                    result: Default::default(),
                    picker: Default::default(),
                    ticket: 0,
                    editor: Default::default(),
                }
            })
        });
        cx.spawn(async move |_| {
            if let Err(e) = result.await {
                let _ = fs::write(data.join("last-error.txt"), format!("{e:#}"));
                std::process::exit(1)
            }
        })
        .detach();
        cx.activate(true);
    });
    Ok(())
}
