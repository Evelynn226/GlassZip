use super::*;
pub type Rect = [f32; 4];
pub fn inside([x, y, w, h]: Rect, p: [f32; 2]) -> bool {
    p[0] >= x && p[1] >= y && p[0] < x + w && p[1] < y + h
}
#[derive(Clone, Default)]
pub struct Hit {
    pub rect: Rect,
    pub id: String,
    pub tip: String,
}
pub fn alpha(color: u32, a: u32) -> u32 {
    color << 8 | a.min(255)
}
pub fn div_at([x, y, w, h]: Rect) -> Div {
    div()
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(w.max(0.)))
        .h(px(h.max(0.)))
}
pub struct Paint<'a> {
    pub root: Div,
    pub hits: Vec<Hit>,
    pub clip: Rect,
    pub hot: &'a str,
    pub sprites: &'a HashMap<String, Pic>,
    pub dark: bool,
    pub fg: u32,
    pub soft: u32,
    pub accent: u32,
    pub base: u32,
    pub rail: u32,
    pub hover: u32,
    pub active: u32,
    pub fs: f32,
}
pub const MINT: u32 = 0x65e6ae;
impl<'a> Paint<'a> {
    fn new(a: &'a ZipApp) -> Self {
        let s = &a.ui;
        let dark = a.dark;
        Self {
            root: div().relative().size_full(),
            hits: vec![],
            clip: [0., 0., s.w, s.h],
            hot: &s.hover,
            sprites: &s.sprites,
            dark,
            fg: if dark { 0xf3f5f4 } else { 0x172b48 },
            soft: if dark { 0xb5c2c2 } else { 0x50637d },
            accent: if dark { MINT } else { 0x057d68 },
            base: if dark { 0x171a1c } else { 0xf5f9ff },
            rail: if dark { 0xffffff23 } else { 0x22487a29 },
            hover: if dark { 0xffffff13 } else { 0x13375910 },
            active: if dark { 0x38e8a424 } else { 0x0087701c },
            fs: number(&a.prefs, "size").clamp(12., 20.),
        }
    }
    pub fn add(&mut self, element: impl IntoElement) {
        self.root = std::mem::replace(&mut self.root, div()).child(element)
    }
    pub fn region(&mut self, r: Rect, f: impl FnOnce(&mut Self)) {
        let old = self.clip;
        let outer = std::mem::replace(
            &mut self.root,
            div_at([r[0] - old[0], r[1] - old[1], r[2], r[3]]).overflow_hidden(),
        );
        self.clip = r;
        f(self);
        self.clip = old;
        let inner = std::mem::replace(&mut self.root, outer);
        self.add(inner)
    }
    fn local(&self, [x, y, w, h]: Rect) -> Rect {
        [x - self.clip[0], y - self.clip[1], w, h]
    }
    pub fn zone(&mut self, r: Rect, id: &str, tip: &str) {
        let [x, y, w, h] = r;
        let [l, t, c, d] = self.clip;
        let a = x.max(l);
        let b = y.max(t);
        let width = (x + w).min(l + c) - a;
        let height = (y + h).min(t + d) - b;
        if width <= 0. || height <= 0. {
            return;
        }
        let rect = [a, b, width, height];
        self.hits.push(Hit {
            rect,
            id: id.into(),
            tip: tip.into(),
        });
        if id.starts_with("input:") {
            self.add(div_at(self.local(rect)).cursor(gpui::CursorStyle::IBeam))
        } else if !matches!(id, "" | "block" | "box" | "move" | "pan") {
            self.add(div_at(self.local(rect)).cursor_pointer())
        }
    }
    pub fn bg(&mut self, r: Rect, color: u32, radius: f32) {
        self.add(div_at(self.local(r)).bg(rgba(color)).rounded(px(radius)))
    }
    pub fn pic(&mut self, r: Rect, pic: &Pic, radius: f32, cover: bool) {
        self.add(
            div_at(self.local(r)).child(
                img(pic.clone())
                    .absolute()
                    .size_full()
                    .object_fit(if cover {
                        ObjectFit::Cover
                    } else {
                        ObjectFit::Fill
                    })
                    .rounded(px(radius)),
            ),
        )
    }
    pub fn text(
        &mut self,
        r: Rect,
        s: impl Into<String>,
        size: f32,
        c: u32,
        align: i32,
        bold: bool,
    ) {
        if r[2] <= 0. {
            return;
        }
        let mut d = div_at(self.local(r))
            .flex()
            .items_center()
            .overflow_hidden()
            .text_size(px(size))
            .line_height(px((size * 1.45).round()))
            .text_color(rgb(c))
            .whitespace_nowrap();
        if align == 0 {
            d = d.justify_center()
        } else if align > 0 {
            d = d.justify_end()
        }
        if bold {
            d = d.font_weight(if size >= 18. {
                gpui::FontWeight::BOLD
            } else {
                gpui::FontWeight::SEMIBOLD
            })
        }
        self.add(d.child(div().min_w(px(0.)).text_ellipsis().child(s.into())))
    }
    pub fn btn(&mut self, r: Rect, id: &str, t: impl Into<String>, on: bool) {
        self.bg(
            r,
            if on {
                self.active
            } else if self.hot == id {
                self.rail
            } else {
                self.hover
            },
            7.,
        );
        self.text(
            [r[0] + 3., r[1], r[2] - 6., r[3]],
            t,
            (self.fs - 1.).clamp(12., 16.),
            if on { self.accent } else { self.fg },
            0,
            on,
        );
        self.zone(r, id, "")
    }
    pub fn slider(&mut self, [x, y, w, h]: Rect, id: &str, value: f32) {
        let v = w * value.clamp(0., 1.);
        let cy = y + h / 2.;
        self.bg([x, cy - 1.8, w, 3.6], self.rail, 2.);
        self.bg([x, cy - 1.8, v, 3.6], alpha(self.accent, 255), 2.);
        if id != "seek" || self.hot == id {
            let radius = if self.hot == id { 6. } else { 5. };
            self.bg(
                [x + v - radius, cy - radius, radius * 2., radius * 2.],
                alpha(self.accent, 255),
                radius,
            )
        }
        self.zone([x, y, w, h], id, "")
    }
}

impl Paint<'_> {
    pub fn outline(&mut self, r: Rect, color: u32, radius: f32) {
        self.add(
            div_at(self.local(r))
                .border_1()
                .border_color(rgba(color))
                .rounded(px(radius)),
        )
    }
    pub fn card(&mut self, r: Rect, opacity: u32, radius: f32) {
        self.bg(r, alpha(self.base, opacity), radius);
        self.outline(r, self.rail, radius)
    }
    pub fn glyph(&mut self, r: Rect, g: &str, c: u32, size: f32) {
        self.add(
            div_at(self.local(r))
                .flex()
                .justify_center()
                .items_center()
                .font_family("Segoe Fluent Icons")
                .text_size(px(size))
                .line_height(px(size + 2.))
                .text_color(rgb(c))
                .child(g.to_string()),
        )
    }
    pub fn icon(&mut self, r: Rect, key: &str) {
        if let Some(pic) = self.sprites.get(key) {
            self.pic(r, pic, 0., false)
        } else {
            self.glyph(
                r,
                if photo(&format!("x.{key}")) {
                    "\u{eb9f}"
                } else {
                    "\u{e8a5}"
                },
                self.soft,
                r[2] * 0.76,
            )
        }
    }
    pub fn tool(&mut self, r: Rect, id: &str, g: &str, tip: &str, on: bool) {
        if self.hot == id || on {
            self.bg(
                r,
                if id == "quit" {
                    0xce3444ff
                } else if on {
                    self.active
                } else {
                    self.hover
                },
                8.,
            )
        }
        self.glyph(
            r,
            g,
            if on {
                self.accent
            } else if self.hot == id && id == "quit" {
                0xffffff
            } else {
                self.fg
            },
            if matches!(id, "min" | "max" | "quit") {
                12.
            } else {
                15.
            },
        );
        self.zone(r, id, tip)
    }
    pub fn primary(&mut self, r: Rect, id: &str, t: &str) {
        self.bg(
            r,
            alpha(self.accent, if self.hot == id { 222 } else { 255 }),
            9.,
        );
        self.text(
            r,
            t,
            self.fs.min(16.),
            if self.dark { 0x08221a } else { 0xffffff },
            0,
            true,
        );
        self.zone(r, id, "")
    }
    pub fn small(&mut self, r: Rect, t: impl Into<String>) {
        self.text(r, t, (self.fs - 2.).clamp(12., 15.), self.soft, -1, false)
    }
    pub fn label(&mut self, r: Rect, t: impl Into<String>) {
        self.text(r, t, self.fs.min(17.), self.fg, -1, false)
    }
    pub fn scroll(&mut self, [x, y, w, h]: Rect, offset: f32, limit: f32, id: &str) {
        if limit <= 0. {
            return;
        }
        let len = (h * h / (h + limit)).max(22.);
        self.bg(
            [x + w - 7., y + (h - len) * offset / limit, 4., len],
            alpha(self.soft, 135),
            2.,
        );
        self.zone([x + w - 12., y, 12., h], id, "")
    }
    pub fn input(&mut self, a: &ZipApp, r: Rect, key: &str, placeholder: &str) {
        let [x, y, w, h] = r;
        let active = a.editor.field == key;
        let e = &a.editor;
        self.bg(r, if self.dark { 0x04080989 } else { 0xffffffcc }, 9.);
        self.outline(
            r,
            if active {
                alpha(self.accent, 230)
            } else {
                self.rail
            },
            9.,
        );
        let value = a.field(key);
        if key == "query" && !active && value.is_empty() {
            self.glyph([x + 5., y, 28., h], "\u{e721}", self.soft, 15.);
            self.text(
                [x + 38., y, w - 46., h],
                placeholder,
                (self.fs - 1.).clamp(12., 16.),
                self.soft,
                -1,
                false,
            );
            self.zone(r, "input:query", "");
            return;
        }
        let text = if !active
            && matches!(key, "output" | "address")
            && value.chars().count() > (w / (self.fs * 0.65)) as usize
        {
            let cap = ((w - 30.) / (self.fs * 0.65)).max(8.) as usize;
            format!(
                "…{}",
                value
                    .chars()
                    .skip(value.chars().count().saturating_sub(cap))
                    .collect::<String>()
            )
        } else if a.masked(key) {
            "•".repeat(value.chars().count())
        } else {
            value.into()
        };
        let offset = if active { e.shift } else { 0. };
        let clip = self.clip;
        let top = y.max(clip[1]);
        let bottom = (y + h).min(clip[1] + clip[3]);
        if top >= bottom {
            return;
        }
        self.region([x + 9., top, w - 18., bottom - top], |b| {
            if active {
                let sel = e.range();
                let start = e.x(sel.start);
                let end = e.x(sel.end);
                if !sel.is_empty() {
                    b.bg(
                        [x + 10. + start, y + 5., end - start, h - 10.],
                        alpha(b.accent, 88),
                        2.,
                    )
                }
            }
            if text.is_empty() {
                b.small([x + 12., y, w - 22., h], placeholder)
            } else {
                b.text(
                    [
                        x + 10. - offset,
                        y,
                        (text.len() as f32 * 24. + 40.).max(w),
                        h,
                    ],
                    text,
                    b.fs - 1.,
                    b.fg,
                    -1,
                    false,
                )
            }
            if active {
                b.bg(
                    [x + 10. + e.x(e.cursor), y + 7., 1.5, h - 14.],
                    alpha(b.accent, 255),
                    0.,
                )
            }
        });
        self.zone(r, &format!("input:{key}"), "")
    }
}
fn sprites() -> HashMap<String, Pic> {
    let icons: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/format_icons.rs"));
    let mut out = HashMap::new();
    for &(k, data) in icons.iter().chain(
        [
            ("brand", include_bytes!("../assets/app.png").as_slice()),
            (
                "folder",
                include_bytes!("../assets/directory.png").as_slice(),
            ),
        ]
        .iter(),
    ) {
        if let Ok(img) = image::load_from_memory(data)
            && let Ok(pic) = picture(img)
        {
            out.insert(k.to_owned(), pic);
        }
    }
    out
}
impl ZipApp {
    fn title(&self, b: &mut Paint) {
        let s = &self.ui;
        let w = s.w;
        b.bg([0., 0., w, 58.], alpha(b.base, 100), 0.);
        b.zone([0., 0., w, 58.], "move", "");
        b.icon([24., 14., 30., 30.], "brand");
        b.add(
            div_at([66., 0., 152., 58.])
                .flex()
                .items_center()
                .font_family("Segoe UI")
                .font_weight(gpui::FontWeight::BOLD)
                .text_size(px(18.))
                .line_height(px(26.))
                .text_color(rgb(b.fg))
                .child("GlassZip"),
        );
        b.zone([18., 6., 150., 46.], "home", "首页");
        let settings = [w - 231., 11., 78., 36.];
        if b.hot == "settings" {
            b.bg(settings, b.hover, 9.)
        }
        b.glyph([w - 226., 11., 28., 36.], "\u{e713}", b.soft, 15.);
        b.text(
            [w - 195., 11., 43., 36.],
            "设置",
            b.fs.min(16.) - 1.,
            b.soft,
            -1,
            false,
        );
        b.zone(settings, "settings", "");
        b.bg([w - 144., 19., 1., 20.], b.rail, 0.);
        for (i, (id, g, t)) in [
            ("min", "\u{e921}", "最小化"),
            (
                "max",
                if s.max { "\u{e923}" } else { "\u{e922}" },
                "最大化 / 还原",
            ),
            ("quit", "\u{e8bb}", "关闭"),
        ]
        .iter()
        .enumerate()
        {
            b.tool([w - 135. + i as f32 * 43., 9., 40., 39.], id, g, t, false)
        }
        b.bg([0., 57., w, 1.], b.rail, 0.);
        let color = if self.ready { b.accent } else { 0xff735c };
        b.bg([34., s.h - 26., 7., 7.], alpha(color, 255), 4.);
        b.small(
            [49., s.h - 45., w - 180., 45.],
            if !self.ready {
                "缺少压缩组件，请重新安装"
            } else if self.ui.panel == "opening" {
                "读取目录中   ·   Esc 取消"
            } else if self.pending["op"] == "drag" {
                "正在拖出所选文件，松开鼠标以复制"
            } else {
                "就绪"
            },
        );
        b.text(
            [w - 162., s.h - 45., 128., 45.],
            concat!("v", env!("CARGO_PKG_VERSION")),
            13.,
            b.soft,
            1,
            false,
        )
    }
    fn landing(&self, b: &mut Paint) -> f32 {
        let (w, h) = (self.ui.w, self.ui.h);
        if self.prefs["showRecent"] == false {
            let mid = w / 2.;
            let cy = h / 2. + 12.;
            let width = (w - 120.).min(660.);
            let height = (h - 146.).min(462.);
            b.card(
                [mid - width / 2., cy - height / 2., width, height],
                132,
                24.,
            );
            b.icon([mid - 61., cy - 149., 122., 122.], "brand");
            b.text(
                [mid - 260., cy - 10., 520., 40.],
                "打开或创建压缩包",
                23.,
                b.fg,
                0,
                true,
            );
            b.text(
                [mid - 250., cy + 33., 500., 30.],
                "拖入压缩包、文件或文件夹",
                14.,
                b.soft,
                0,
                false,
            );
            b.primary([mid - 171., cy + 92., 164., 43.], "open", "打开压缩包");
            b.btn([mid + 7., cy + 92., 164., 43.], "new", "新建压缩包", false);
            return 0.;
        }
        let left = (w * 0.43).clamp(318., 510.);
        let x = left + 26.;
        let width = w - x - 35.;
        let cy = (h - 20.) * 0.5;
        b.card([32., 82., left - 42., h - 135.], 125, 20.);
        let sz = ((h - 334.) * 0.44).clamp(80., 166.);
        let mid = left / 2. + 11.;
        b.icon([mid - sz / 2., cy - sz - 35., sz, sz], "brand");
        b.text(
            [35., cy - 22., left - 47., 43.],
            "打开或创建压缩包",
            23.,
            b.fg,
            0,
            true,
        );
        b.text(
            [35., cy + 25., left - 47., 32.],
            "拖入压缩包、文件或文件夹",
            14.,
            b.soft,
            0,
            false,
        );
        let bw = (left - 100.).min(256.);
        b.primary([mid - bw / 2., cy + 79., bw, 45.], "open", "打开压缩包");
        b.btn(
            [mid - bw / 2., cy + 135., bw, 44.],
            "new",
            "新建压缩包",
            false,
        );
        b.text([x, 84., width - 90., 48.], "最近打开", 20., b.fg, -1, true);
        if !self.recent.is_empty() {
            b.btn([x + width - 80., 92., 80., 33.], "clear", "清空记录", false)
        }
        let area = [x - 5., 145., width + 10., h - 210.];
        let limit = (self.recent.len() as f32 * 68. - area[3]).max(0.);
        b.region(area, |b| {
            if self.recent.is_empty() {
                b.glyph([x, cy - 52., width, 48.], "\u{e81c}", b.soft, 32.);
                b.text(
                    [x, cy + 5., width, 35.],
                    "打开过的压缩包会显示在这里",
                    14.,
                    b.soft,
                    0,
                    false,
                )
            }
            for (i, f) in self.recent.iter().enumerate() {
                let y = area[1] + 68. * i as f32 - self.ui.scroll;
                let path = get(f, "path");
                let id = format!("archive:{i}");
                let r = [x - 3., y, width - 4., 62.];
                b.bg(
                    r,
                    if b.hot == id {
                        b.rail
                    } else {
                        alpha(b.base, 135)
                    },
                    11.,
                );
                b.icon([x + 9., y + 9., 42., 42.], &ext(path));
                b.label([x + 63., y + 5., width - 116., 26.], base(path));
                b.small(
                    [x + 63., y + 30., width - 116., 23.],
                    format!(
                        "{}   ·   {}",
                        bytes(f["bytes"].as_u64().unwrap_or_default()),
                        path
                    ),
                );
                b.zone(r, &id, path);
                b.tool(
                    [x + width - 45., y + 15., 30., 30.],
                    &format!("forget:{i}"),
                    "\u{e711}",
                    "从记录中移除",
                    false,
                )
            }
        });
        b.scroll(area, self.ui.scroll, limit, "panelScroll");
        limit
    }
    fn files(&self, b: &mut Paint) {
        let s = &self.ui;
        let (w, h) = (s.w, s.h);
        let a = &self.browser;
        let grid = self.grid();
        let l = s.layout;
        let picked = a.selected.len();
        b.card([32., 70., 40., 39.], 178, 9.);
        b.tool([32., 70., 40., 39.], "home", "\u{e80f}", "首页", false);
        b.text(
            [82., 68., w - 420., 43.],
            base(&a.path),
            18.,
            b.fg,
            -1,
            true,
        );
        if !self.parents.is_empty() {
            b.zone([82., 68., w - 420., 43.], "parent", "返回外层压缩包")
        }
        let split = if picked == 0 { 39. } else { 0. };
        let x = w - 280. - split;
        b.card(
            [x, 70., 115. + split, 39.],
            if b.dark { 210 } else { 175 },
            9.,
        );
        let smart = [x, 70., 115., 39.];
        if b.hot == "smart" {
            b.bg(smart, b.hover, 9.)
        }
        b.glyph([x + 11., 70., 24., 39.], "\u{e945}", b.fg, 16.);
        b.text(
            [x + 37., 70., 75., 39.],
            if picked > 0 {
                "解压所选"
            } else {
                "智能解压"
            },
            b.fs.min(16.) - 1.,
            b.fg,
            0,
            false,
        );
        b.zone(smart, "smart", "");
        if picked == 0 {
            b.bg([x + 115., 71., 1., 37.], b.rail, 0.);
            b.tool(
                [x + 116., 70., 38., 39.],
                "menu:smart",
                "\u{e70d}",
                "更多解压方式",
                false,
            )
        }
        let dest = [w - 153., 70., 121., 39.];
        let ink = if b.dark { 0x08221a } else { 0xffffff };
        b.bg(
            dest,
            alpha(b.accent, if b.hot == "dest" { 222 } else { 255 }),
            9.,
        );
        b.glyph([w - 141., 70., 24., 39.], "\u{e896}", ink, 15.);
        b.text(
            [w - 114., 70., 76., 39.],
            "解压到…",
            b.fs.min(16.) - 1.,
            ink,
            0,
            true,
        );
        b.zone(dest, "dest", "");
        b.card(
            [32., 124., w - 64., h - 170.],
            if b.dark { 167 } else { 175 },
            17.,
        );
        for (i, (id, g, tip)) in [
            ("back", "\u{e76b}", "后退  Alt + ←"),
            ("forward", "\u{e76c}", "前进  Alt + →"),
            ("up", "\u{e74a}", "上一级"),
        ]
        .iter()
        .enumerate()
        {
            let enabled = match *id {
                "back" => !a.back.is_empty() || !self.parents.is_empty(),
                "forward" => !a.forward.is_empty(),
                _ => {
                    !a.place.query.is_empty()
                        || !a.place.folder.is_empty()
                        || !self.parents.is_empty()
                }
            };
            let r = [46. + i as f32 * 35., 140., 33., 34.];
            if enabled {
                b.tool(r, id, g, tip, false)
            } else {
                b.glyph(r, g, if b.dark { 0x667278 } else { 0x96a5b8 }, 14.)
            }
        }
        let search = (w * 0.25).min(328.);
        let sx = w - search - 133.;
        let mut start = 161.;
        if !self.parents.is_empty() {
            b.btn([start, 141., 94., 32.], "parent", "外层压缩包", true);
            start += 100.
        }
        let width = sx - start - 8.;
        if width > 32. {
            b.region([start, 137., width, 40.], |b| {
                let parts = a
                    .place
                    .folder
                    .split('/')
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>();
                let mut x = start;
                let root = [x, 141., 65., 32.];
                if b.hot == "folder:" {
                    b.bg(root, b.hover, 8.)
                }
                b.text(root, "根目录", b.fs.min(16.) - 1., b.soft, 0, false);
                b.zone(root, "folder:", "");
                x += 70.;
                let mut show = parts.len();
                let mut rem = width - 70.;
                while show > 0 && rem >= 48. {
                    let size = (parts[show - 1].chars().count() as f32 * 15. + 27.).min(140.);
                    if rem < size && show < parts.len() {
                        break;
                    }
                    rem -= size;
                    show -= 1
                }
                for i in show..parts.len() {
                    let n = (parts[i].chars().count() as f32 * 15. + 27.)
                        .min(140.)
                        .min(sx - x - 4.);
                    if n < 18. {
                        break;
                    }
                    b.btn(
                        [x, 141., n - 4., 32.],
                        &format!("folder:{}", parts[..=i].join("/")),
                        parts[i],
                        false,
                    );
                    x += n
                }
            });
        }
        b.input(self, [sx, 139., search, 36.], "query", "搜索包内文件");
        if !a.place.query.is_empty() {
            b.tool(
                [sx + search - 32., 142., 29., 30.],
                "clearQuery",
                "\u{e711}",
                "清空搜索",
                false,
            )
        }
        b.bg(
            [w - 124., 138., 81., 38.],
            if b.dark { 0x06090a68 } else { 0xffffff96 },
            10.,
        );
        b.tool(
            [w - 121., 139., 36., 36.],
            "view:list",
            "\u{ea37}",
            "列表视图",
            !grid,
        );
        b.tool(
            [w - 82., 139., 36., 36.],
            "view:grid",
            "\u{e80a}",
            "网格视图",
            grid,
        );
        b.bg([33., 189., w - 66., 1.], b.rail, 0.);
        let col = [
            (84., w - 513.),
            (w - 425., 116.),
            (w - 303., 92.),
            (w - 206., 156.),
        ];
        if !grid {
            for (i, (k, t)) in [
                ("name", "名称"),
                ("size", "大小"),
                ("method", "压缩方式"),
                ("time", "修改时间"),
            ]
            .iter()
            .enumerate()
            {
                let (x, width) = col[i];
                let r = [x, 191., width, 34.];
                let suffix = if a.sort == *k || a.sort.is_empty() && i == 0 {
                    if a.reverse { "  ↓" } else { "  ↑" }
                } else {
                    ""
                };
                b.small(r, format!("{t}{suffix}"));
                b.zone(r, &format!("sort:{k}"), "排序")
            }
        }
        b.zone(l.area, "box", "");
        b.region(l.area, |b| {
            if a.rows.is_empty() {
                b.text(
                    l.area,
                    if a.place.query.is_empty() {
                        "此文件夹为空"
                    } else {
                        "没有找到匹配的文件"
                    },
                    b.fs,
                    b.soft,
                    0,
                    false,
                )
            }
            for i in l.visible(a.rows.len(), a.place.scroll) {
                let e = &a.rows[i];
                let id = format!("row:{i}");
                let r = l.cell(i, a.place.scroll);
                let [x, y, cw, ch] = r;
                let on = a.selected.contains(&i);
                if on || b.hot == id {
                    b.bg(r, if on { b.active } else { b.hover }, 9.)
                }
                if on {
                    if grid {
                        b.outline(r, alpha(b.accent, 122), 9.)
                    } else {
                        b.bg([x, y + 7., 3., ch - 14.], alpha(b.accent, 255), 2.)
                    }
                }
                let key = if e.dir { "folder".into() } else { ext(&e.path) };
                let name = if a.place.query.is_empty() {
                    base(&e.path)
                } else {
                    e.path
                        .strip_prefix(&a.place.folder)
                        .unwrap_or(&e.path)
                        .trim_start_matches('/')
                };
                let name = if e.encrypted {
                    format!("🔒 {name}")
                } else {
                    name.to_owned()
                };
                if grid {
                    let tile = self.tile();
                    let side = tile.min(cw - 12.);
                    if let Some(Some(p)) = self.cache.get(&e.path) {
                        b.pic([x + 12., y + 8., cw - 24., ch - 44.], p, 9., true)
                    } else {
                        b.icon(
                            [
                                x + (cw - side) / 2.,
                                y + 7. + (tile - side) / 2.,
                                side,
                                side,
                            ],
                            &key,
                        )
                    }
                    b.text(
                        [x + 4., y + ch - 33., cw - 8., 28.],
                        name,
                        b.fs - 1.,
                        b.fg,
                        0,
                        false,
                    )
                } else {
                    b.icon([x + 9., y + 5., 27., 27.], &key);
                    b.label([col[0].0, y, col[0].1 - 6., ch], name);
                    for (j, t) in [
                        if e.dir { String::new() } else { bytes(e.size) },
                        e.method.clone(),
                        e.modified.clone(),
                    ]
                    .iter()
                    .enumerate()
                    {
                        b.small([col[j + 1].0, y, col[j + 1].1 - 7., ch], t)
                    }
                }
                b.zone(r, &id, &e.path)
            }
            if let Some(r) = s.box_rect {
                b.bg(r, alpha(b.accent, 45), 2.);
                b.outline(r, alpha(b.accent, 200), 2.)
            }
        });
        b.scroll(l.area, a.place.scroll, l.limit, "scroll");
        b.bg([33., h - 88., w - 66., 1.], b.rail, 0.);
        let info = if picked > 0 {
            format!("已选择 {picked} / {} 项　·　拖出以复制", a.rows.len())
        } else {
            format!(
                "{} 个项目　·　压缩包 {}　·　空白处框选，拖出以复制，空格预览",
                a.rows.len(),
                bytes(a.bytes)
            )
        };
        b.small(
            [49., h - 87., w - if grid { 282. } else { 100. }, 40.],
            info,
        );
        if grid {
            b.tool(
                [w - 221., h - 83., 33., 32.],
                "smaller",
                "\u{e738}",
                "缩小",
                false,
            );
            b.slider(
                [w - 181., h - 83., 98., 32.],
                "sl:tileSize",
                (self.tile() - 72.) / 192.,
            );
            b.tool(
                [w - 76., h - 83., 33., 32.],
                "bigger",
                "\u{e710}",
                "放大",
                false,
            )
        }
    }
}

impl ZipApp {
    // Windows pauses GPUI's vsync callbacks for a DWM-cloaked window. Use a
    // short-lived timer and explicitly invalidate once the glass is ready.
    fn schedule_reveal(&self, w: &Window, cx: &mut Cx<Self>) {
        let start = Instant::now();
        cx.spawn_in(w, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(8))
                    .await;
                let done = this.update_in(cx, |a, w, cx| {
                    if a.closing {
                        return true;
                    }
                    let state = rf_glass::state(a.hwnd);
                    let elapsed = start.elapsed();
                    if look::pending(&state, a.ui.panel == "opening", elapsed) {
                        return false;
                    }
                    let live = state == rf_glass::GlassState::Running;
                    if elapsed < Duration::from_millis(580)
                        && a.ui.painted != Some((live, a.ui.panel))
                    {
                        a.ui.live = live;
                        cx.notify();
                        w.refresh();
                        unsafe {
                            windows_sys::Win32::Graphics::Gdi::InvalidateRect(
                                a.hwnd as _,
                                std::ptr::null(),
                                0,
                            );
                        }
                        return false;
                    }
                    a.ui.revealed = true;
                    look::cloak(a.hwnd, false);
                    rf_glass::set_opening(a.hwnd, false);
                    rf_glass::shown(a.hwnd);
                    cx.notify();
                    true
                });
                if !matches!(done, Ok(false)) {
                    break;
                }
            }
        })
        .detach();
    }
}
impl Render for ZipApp {
    fn render(&mut self, w: &mut Window, cx: &mut Cx<Self>) -> impl IntoElement {
        let width = f32::from(w.viewport_size().width);
        let height = f32::from(w.viewport_size().height);
        self.ui.w = width;
        self.ui.h = height;
        if self.ui.painted.is_none() {
            self.ui.sprites = sprites();
            self.ui.live = rf_glass::state(self.hwnd) == rf_glass::GlassState::Running;
            self.schedule_reveal(w, cx);
        }
        if !self.ui.revealed {
            self.ui.painted = Some((self.ui.live, self.ui.panel));
        }
        if self.ui.max != w.is_maximized() {
            self.ui.max = w.is_maximized();
            look::frame(self.hwnd, self.ui.max)
        }
        self.ui.layout = Layout::new(
            width,
            height,
            self.grid(),
            self.tile(),
            self.browser.rows.len(),
        );
        self.browser.place.scroll = self.browser.place.scroll.min(self.ui.layout.limit);
        if self.ui.panel == "preview" && self.preview.pic.is_none() {
            self.preview.wrap(
                ((width - 125.) / (number(&self.prefs, "size").clamp(12., 20.) * 0.65)).max(4.)
                    as usize,
            )
        }
        self.load_thumb(w, cx);
        self.shape_editor(w);
        let blend = if let Some(start) = self.ui.fade_in {
            let t = (start.elapsed().as_secs_f32() / 0.16).min(1.);
            if t < 1. {
                w.request_animation_frame()
            } else {
                self.ui.fade_in = None
            }
            t * t * (3. - 2. * t)
        } else {
            1.
        };
        let mut b = Paint::new(self);
        let r = [0., 0., width, height];
        let opacity = if self.ui.live {
            let wash = (number(&self.prefs, "wash") * 2.55).clamp(25., 245.);
            (255. - (255. - wash) * blend) as u32
        } else {
            255
        };
        b.bg(r, alpha(b.base, opacity), 0.);
        if self.ui.live {
            let hue = number(&self.prefs, "hue") / 360.;
            b.add(div_at(r).bg(gpui::hsla(
                hue,
                0.52,
                if self.dark { 0.24 } else { 0.73 },
                number(&self.prefs, "tint") * 0.0024 * blend,
            )));
        }
        let mut limit = 0.;
        if !self.compact {
            self.title(&mut b);
            if self.browser.path.is_empty() {
                if self.ui.panel != "opening" {
                    limit = self.landing(&mut b)
                }
            } else {
                self.files(&mut b)
            }
        }
        if !self.ui.panel.is_empty() {
            limit = self.overlay(&mut b)
        }
        if !self.ui.menu.is_empty() {
            self.popup(&mut b)
        }
        if self.announce
            && self.ui.drag.is_none()
            && self.ui.panel.is_empty()
            && self.ui.menu.is_empty()
            && let update::Status::Available(tag) = &self.update
        {
            let x = width - 394.;
            let y = height - 113.;
            b.zone([x, y, 360., 58.], "block", "");
            b.card([x, y, 360., 58.], 255, 14.);
            b.text(
                [x + 15., y, 179., 58.],
                format!("发现新版本  v{tag}"),
                15.,
                b.fg,
                -1,
                true,
            );
            b.primary([x + 195., y + 11., 111., 36.], "release", "前往发布页");
            b.tool(
                [x + 315., y + 12., 34., 34.],
                "later",
                "\u{e711}",
                "稍后再说",
                false,
            );
        } else if let Some((note, _)) = &self.ui.note {
            let ww = (width - 34.).min(note.chars().count() as f32 * 15. + 42.);
            let rect = [(width - ww) / 2., height - 65., ww, 36.];
            b.bg(rect, 0x0c201df9, 10.);
            b.text(rect, note, 14., 0xf3faf6, 0, false)
        } else if self.ui.tips.is_some_and(|t| t.elapsed().as_millis() > 480)
            && self.ui.drag.is_none()
            && self.ui.menu.is_empty()
        {
            let tip = self.ui.hit(self.ui.point).tip;
            if !tip.is_empty() {
                let [x, y] = self.ui.point;
                let wid = (tip.chars().count() as f32 * 13. + 24.).min(width - 28.);
                let rect = [
                    (x - wid / 2.).clamp(8., width - wid - 8.),
                    if y < 55. { y + 24. } else { y - 40. },
                    wid,
                    30.,
                ];
                b.bg(rect, 0x10221ff8, 7.);
                b.text(rect, tip, 12., 0xffffff, 0, false)
            }
        }
        let body = b.root;
        self.ui.hits = b.hits;
        self.ui.limit = limit.max(0.);
        if self.ui.scroll > self.ui.limit {
            self.ui.scroll = self.ui.limit;
            cx.notify()
        }
        div()
            .id("glasszip")
            .relative()
            .size_full()
            .overflow_hidden()
            .track_focus(&self.focus)
            .font_family(get(&self.prefs, "font").to_owned())
            .on_key_down(cx.listener(Self::key))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::up))
            .on_mouse_move(cx.listener(Self::motion))
            .on_scroll(cx.listener(Self::wheel))
            .on_drop(cx.listener(|a, p: &ExternalPaths, _, cx| {
                a.drop_paths(p);
                cx.notify()
            }))
            .child(body)
            .child(self.input_layer(cx))
    }
}
