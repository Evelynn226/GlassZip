//! Search the same DirectWrite families that GPUI can render.
use super::*;
pub const ROWS: usize = 7;
#[derive(Default)]
pub struct Picker {
    pub names: Vec<String>,
    pub query: String,
    pub matches: Vec<usize>,
    pub cursor: usize,
    pub offset: f32,
    lines: f32,
}
fn compact(s: &str) -> String {
    s.to_lowercase().replace([' ', '-', '_'], "")
}
fn normalize(s: &str) -> String {
    compact(s)
        .replace("微软雅黑", "microsoftyahei")
        .replace("宋体", "simsun")
        .replace("黑体", "simhei")
        .replace("楷体", "kaiti")
}
impl Picker {
    pub fn open(&mut self, names: impl FnOnce() -> Vec<String>, current: &str) {
        if self.names.is_empty() {
            self.names = names();
            self.names.sort_by_cached_key(|s| s.to_lowercase());
        }
        let mut lines = 3u32;
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::*;
            SystemParametersInfoW(
                SPI_GETWHEELSCROLLLINES,
                0,
                (&mut lines as *mut u32).cast(),
                0,
            );
        }
        self.lines = lines.clamp(1, 100) as f32;
        self.filter(String::new());
        self.cursor = self
            .matches
            .iter()
            .position(|&i| normalize(&self.names[i]) == normalize(current))
            .unwrap_or(0);
        self.offset = self.cursor.saturating_sub(ROWS / 2).min(self.limit()) as f32;
    }
    fn limit(&self) -> usize {
        self.matches.len().saturating_sub(ROWS)
    }
    pub fn filter(&mut self, s: String) {
        let literal = compact(&s);
        let query = normalize(&s);
        self.query = s;
        let mut hits = Vec::new();
        for (i, name) in self.names.iter().enumerate() {
            let key = normalize(name);
            if let Some(pos) = key.find(&query).or_else(|| compact(name).find(&literal)) {
                hits.push((!query.is_empty() && key != query, pos, i));
            }
        }
        hits.sort_unstable();
        self.matches = hits.into_iter().map(|(_, _, i)| i).collect();
        self.cursor = 0;
        self.offset = 0.;
    }
    pub fn selected(&self) -> Option<&str> {
        self.matches
            .get(self.cursor)
            .map(|&i| self.names[i].as_str())
    }
    pub fn step(&mut self, delta: isize) {
        self.cursor = self
            .cursor
            .saturating_add_signed(delta)
            .min(self.matches.len().saturating_sub(1));
        self.offset = self.offset.round().clamp(
            self.cursor.saturating_sub(ROWS - 1) as f32,
            self.cursor as f32,
        );
    }
    pub fn seek(&mut self, position: f32) {
        self.offset = position.clamp(0., self.limit() as f32);
        let top = self.offset.round() as usize;
        self.cursor = self.cursor.clamp(top, top + ROWS - 1);
    }
    pub fn scroll(&mut self, delta: gpui::ScrollDelta) {
        // GPUI distributes one notch over multiple frames. Keep the fractions.
        let rows = match delta {
            gpui::ScrollDelta::Lines(p) => p.y / self.lines,
            gpui::ScrollDelta::Pixels(p) => (f32::from(p.y) / 34.).clamp(-2., 2.),
        };
        self.seek(self.offset - rows);
    }
}
impl ZipApp {
    pub fn close_menu(&mut self) {
        if self.ui.menu == "font" {
            self.edit("")
        }
        self.ui.menu.clear()
    }
    pub fn font_popup(&self, b: &mut Paint) {
        let f = &self.fonts;
        let [ax, ay] = self.ui.menu_at;
        let w = 304.;
        let h = f.matches.len().clamp(1, ROWS) as f32 * 34. + 16.;
        let x = ax.min(self.ui.w - w - 12.).max(10.);
        let field = (ay - 43.).clamp(12., self.ui.h - 49.);
        let y = if field + 43. + ROWS as f32 * 34. + 16. <= self.ui.h - 7. || field < 270. {
            (field + 43.).min(self.ui.h - h - 6.)
        } else {
            (field - h - 6.).max(7.)
        };
        b.zone([0., 0., self.ui.w, self.ui.h], "block", "");
        b.bg([x, field, w, 37.], alpha(b.base, 255), 8.);
        b.input(self, [x, field, w, 37.], "fontQuery", "输入字体名称搜索");
        b.card([x, y, w, h], 255, 12.);
        let top = f.offset.round() as usize;
        if f.matches.is_empty() {
            b.text([x, y + 8., w, 34.], "没有匹配的字体", 14., b.soft, 0, false);
        }
        for (i, &index) in f.matches.iter().enumerate().skip(top).take(ROWS) {
            let name = &f.names[index];
            let id = format!("choice:font:{name}");
            let r = [x + 8., y + 8. + (i - top) as f32 * 34., w - 20., 33.];
            if f.cursor == i || b.hot == id {
                b.bg(r, if f.cursor == i { b.active } else { b.hover }, 7.)
            }
            b.text(
                [x + 20., r[1], w - 65., r[3]],
                name,
                b.fs.min(16.),
                if f.cursor == i { b.accent } else { b.fg },
                -1,
                false,
            );
            if name == get(&self.prefs, "font") {
                b.glyph([x + w - 44., r[1], 26., r[3]], "\u{e73e}", b.accent, 14.)
            }
            b.zone(r, &id, "")
        }
        if f.limit() > 0 {
            let bar = ROWS as f32 * 34.;
            b.zone([x + w - 14., y + 8., 14., bar], "fontScroll", "");
            let len = (bar * ROWS as f32 / f.matches.len() as f32).max(20.);
            b.bg(
                [
                    x + w - 8.,
                    y + 8. + (bar - len) * f.offset / f.limit() as f32,
                    3.,
                    len,
                ],
                alpha(b.soft, 150),
                2.,
            );
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filter_and_scroll() {
        let mut p = Picker::default();
        p.open(
            || {
                (0..40)
                    .map(|i| format!("Family {i:02}"))
                    .chain(["微软雅黑 UI".into(), "MiSans TC".into()])
                    .collect()
            },
            "Family 00",
        );
        p.lines = 3.;
        for _ in 0..12 {
            p.scroll(gpui::ScrollDelta::Lines(gpui::point(0., -0.25)))
        }
        assert_eq!(p.offset.round(), 1.);
        p.step(80);
        assert_eq!(p.offset as usize, p.limit());
        for query in [
            "微软雅黑",
            "雅黑",
            "Microsoft YaHei",
            "mi sans tc",
            "MISANS",
        ] {
            p.filter(query.into());
            assert!(p.selected().is_some(), "{query}");
            assert_eq!(p.offset, 0.);
        }
        p.filter("does not exist".into());
        p.step(1);
        assert!(p.selected().is_none())
    }
}
