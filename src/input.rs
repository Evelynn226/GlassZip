//! Single-line GPUI text editing. Rust stores byte offsets and Windows IME uses UTF-16.
use super::*;
use gpui::{ElementInputHandler, EntityInputHandler, Pixels, Point, UTF16Selection, point};
use std::ops::Range;

#[derive(Default)]
pub struct Editor {
    pub field: String,
    pub cursor: usize,
    pub anchor: usize,
    pub marked: Option<Range<usize>>,
    pub positions: Vec<(usize, f32)>,
    pub shift: f32,
}
fn byte(s: &str, offset: usize) -> usize {
    let mut n = 0;
    for (i, c) in s.char_indices() {
        if n >= offset {
            return i;
        }
        n += c.len_utf16()
    }
    s.len()
}
fn convert(s: &str, r: Range<usize>) -> Range<usize> {
    byte(s, r.start)..byte(s, r.end)
}
fn utf(s: &str, r: Range<usize>) -> Range<usize> {
    s[..r.start].encode_utf16().count()..s[..r.end].encode_utf16().count()
}
impl Editor {
    pub fn range(&self) -> Range<usize> {
        self.anchor.min(self.cursor)..self.anchor.max(self.cursor)
    }
    pub fn x(&self, i: usize) -> f32 {
        self.positions
            .iter()
            .find(|(j, _)| *j == i)
            .map_or(0., |p| p.1)
            - self.shift
    }
    pub fn index(&self, x: f32) -> usize {
        self.positions
            .iter()
            .min_by(|a, b| {
                (a.1 - self.shift - x)
                    .abs()
                    .total_cmp(&(b.1 - self.shift - x).abs())
            })
            .map_or(0, |p| p.0)
    }
}
impl ZipApp {
    pub fn field(&self, k: &str) -> &str {
        match k {
            "address" => &self.picker.address,
            "name" => &self.picker.name,
            "fontQuery" => &self.fonts.query,
            "query" => &self.browser.place.query,
            "output" => &self.form.output,
            "pass" => &self.form.pass,
            "confirm" => &self.form.confirm,
            "label" => &self.form.label,
            _ => "",
        }
    }
    pub fn masked(&self, k: &str) -> bool {
        matches!(k, "pass" | "confirm") && !self.form.reveal
    }
    pub fn edit(&mut self, k: &str) {
        let n = self.field(k).len();
        self.editor = Editor {
            field: k.into(),
            cursor: n,
            anchor: n,
            ..Default::default()
        }
    }
    fn insert(
        &mut self,
        r: Option<Range<usize>>,
        text: &str,
        w: &mut Window,
        cx: &mut Cx<Self>,
    ) -> Range<usize> {
        let e = &self.editor;
        let mut s = self.field(&e.field).to_owned();
        let range = r
            .map(|r| convert(&s, r))
            .or_else(|| e.marked.clone())
            .unwrap_or_else(|| e.range());
        if range.start > range.end
            || !s.is_char_boundary(range.start)
            || !s.is_char_boundary(range.end)
        {
            return 0..0;
        }
        let text = text
            .chars()
            .filter(|c| !c.is_control())
            .take(4096)
            .collect::<String>();
        let span = range.start..range.start + text.len();
        if s.len() + text.len() - range.len() > 32768 {
            return 0..0;
        }
        s.replace_range(range, &text);
        match e.field.as_str() {
            "fontQuery" => self.fonts.filter(s),
            "query" => {
                self.browser.place.query = s;
                self.browser.place.scroll = 0.;
                self.browser.rebuild()
            }
            "address" => self.picker.address = s,
            "name" => self.picker.name = s,
            "pass" => self.form.pass = s,
            "confirm" => self.form.confirm = s,
            "label" => self.form.label = s,
            "output" => self.form.output = s,
            _ => return 0..0,
        }
        self.editor.cursor = span.end;
        self.editor.anchor = span.end;
        self.editor.marked = None;
        w.notify_text_input_changed(&self.focus);
        cx.notify();
        span
    }
    pub fn edit_key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Cx<Self>) -> bool {
        let k = &e.keystroke;
        let m = k.modifiers;
        let name = k.key.as_str();
        let f = self.editor.field.as_str();
        if f.is_empty() {
            return false;
        }
        let s = self.field(f).to_owned();
        let i = self.editor.cursor.min(s.len());
        let left = s[..i].char_indices().next_back().map_or(0, |(j, _)| j);
        let right = s[i..].chars().next().map_or(i, |ch| i + ch.len_utf8());
        let range = self.editor.range();
        match name {
            "escape" => {
                let query = f == "query";
                self.edit("");
                if query {
                    self.browser.place.query.clear();
                    self.browser.rebuild()
                }
            }
            "a" if m.control => {
                self.editor.anchor = 0;
                self.editor.cursor = s.len()
            }
            "v" if m.control => {
                if let Some(s) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    self.insert(None, &s, w, cx);
                }
            }
            "c" | "x" if m.control => {
                if !range.is_empty() && !matches!(f, "pass" | "confirm") {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(s[range].to_owned()));
                    if name == "x" {
                        self.insert(None, "", w, cx);
                    }
                }
            }
            "backspace" | "delete" => {
                if range.is_empty() {
                    self.editor.anchor = if name == "backspace" { left } else { right }
                }
                self.insert(None, "", w, cx);
            }
            "left" | "right" | "home" | "end" => {
                let pos = match name {
                    "home" => 0,
                    "end" => s.len(),
                    "left" if !range.is_empty() && !m.shift => range.start,
                    "right" if !range.is_empty() && !m.shift => range.end,
                    "left" => left,
                    _ => right,
                };
                self.editor.cursor = pos;
                if !m.shift {
                    self.editor.anchor = pos
                }
            }
            "tab" => {
                let next = match (self.ui.panel, f) {
                    ("pack", "output") if self.form.encrypt => "pass",
                    ("pack", "pass") => "confirm",
                    ("pack", _) => "output",
                    ("vault", "label") => "pass",
                    ("vault", _) => "label",
                    _ => "",
                };
                self.edit(next)
            }
            "enter" if self.editor.marked.is_none() => {
                let action = match self.ui.panel {
                    "picker" => {
                        if f == "address" {
                            "go"
                        } else {
                            "accept"
                        }
                    }
                    "vault" => "vaultSave",
                    "pack" => "compress",
                    "password" => "retry",
                    _ => "",
                };
                if action.is_empty() {
                    self.edit("")
                } else {
                    self.act(action, w, cx)
                }
            }
            _ => return true,
        }
        w.notify_text_selection_changed(&self.focus);
        cx.stop_propagation();
        cx.notify();
        true
    }
    pub fn shape_editor(&mut self, w: &Window) {
        let e = &self.editor;
        if e.field.is_empty() {
            return;
        }
        let id = format!("input:{}", e.field);
        let width = self
            .ui
            .hits
            .iter()
            .find(|h| h.id == id)
            .map_or(160., |h| h.rect[2] - 24.);
        let s = self.field(&e.field);
        let hide = self.masked(&e.field);
        let display = if hide {
            "•".repeat(s.chars().count())
        } else {
            s.to_string()
        };
        let run = gpui::TextRun {
            len: display.len(),
            font: gpui::font(get(&self.prefs, "font").to_string()),
            color: rgb(0).into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = w.text_system().shape_line(
            display.into(),
            px(number(&self.prefs, "size").clamp(12., 20.) - 1.),
            &[run],
            None,
        );
        self.editor.positions = s
            .char_indices()
            .map(|(i, _)| i)
            .chain([s.len()])
            .enumerate()
            .map(|(n, i)| {
                (
                    i,
                    line.x_for_index(if hide { n * "•".len() } else { i })
                        .into(),
                )
            })
            .collect();
        let e = &mut self.editor;
        let x = e.x(e.cursor);
        if x > width {
            e.shift += x - width
        } else if x < 0. {
            e.shift = (e.shift + x).max(0.)
        }
    }
    pub fn input_layer(&self, cx: &Cx<Self>) -> Div {
        let mut layer = div().absolute().size_full();
        if self.editor.field.is_empty() {
            return layer;
        }
        let id = format!("input:{}", self.editor.field);
        if let Some(hit) = self.ui.hits.iter().find(|h| h.id == id) {
            let [x, y, width, h] = hit.rect;
            let focus = self.focus.clone();
            let entity = cx.entity();
            let bounds = Bounds::new(point(px(x + 10.), px(y)), size(px(width - 20.), px(h)));
            layer = layer.child(
                gpui::canvas(
                    |_, _, _| (),
                    move |_, _, w, cx| {
                        w.handle_input(&focus, ElementInputHandler::new(bounds, entity), cx)
                    },
                )
                .size_full(),
            )
        }
        layer
    }
}
impl EntityInputHandler for ZipApp {
    fn text_for_range(
        &mut self,
        r: Range<usize>,
        adjust: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Cx<Self>,
    ) -> Option<String> {
        let s = self.field(&self.editor.field);
        let r = convert(s, r);
        *adjust = Some(utf(s, r.clone()));
        Some(
            if matches!(self.editor.field.as_str(), "pass" | "confirm") {
                "•".repeat(s[r].encode_utf16().count())
            } else {
                s[r].into()
            },
        )
    }
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Cx<Self>,
    ) -> Option<UTF16Selection> {
        let e = &self.editor;
        Some(UTF16Selection {
            range: utf(self.field(&e.field), e.range()),
            reversed: e.anchor > e.cursor,
        })
    }
    fn set_selected_text_range(&mut self, r: Range<usize>, w: &mut Window, cx: &mut Cx<Self>) {
        let r = convert(self.field(&self.editor.field), r);
        self.editor.anchor = r.start;
        self.editor.cursor = r.end;
        w.notify_text_selection_changed(&self.focus);
        cx.notify()
    }
    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Cx<Self>) -> Option<usize> {
        Some(self.field(&self.editor.field).encode_utf16().count())
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Cx<Self>) -> Option<Range<usize>> {
        self.editor
            .marked
            .clone()
            .map(|r| utf(self.field(&self.editor.field), r))
    }
    fn unmark_text(&mut self, w: &mut Window, cx: &mut Cx<Self>) {
        self.editor.marked = None;
        w.notify_text_input_changed(&self.focus);
        cx.notify()
    }
    fn replace_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        w: &mut Window,
        cx: &mut Cx<Self>,
    ) {
        self.insert(r, s, w, cx);
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        sel: Option<Range<usize>>,
        w: &mut Window,
        cx: &mut Cx<Self>,
    ) {
        let span = self.insert(r, s, w, cx);
        if !span.is_empty() {
            if let Some(sel) = sel {
                let s = &self.field(&self.editor.field)[span.clone()];
                let sub = convert(s, sel);
                self.editor.anchor = span.start + sub.start;
                self.editor.cursor = span.start + sub.end
            }
            self.editor.marked = Some(span)
        }
    }
    fn bounds_for_range(
        &mut self,
        r: Range<usize>,
        b: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Cx<Self>,
    ) -> Option<Bounds<Pixels>> {
        let e = &self.editor;
        let r = convert(self.field(&e.field), r);
        Some(Bounds::from_corners(
            point(b.left() + px(e.x(r.start)), b.top()),
            point(b.left() + px(e.x(r.end) + 1.), b.bottom()),
        ))
    }
    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Cx<Self>,
    ) -> Option<usize> {
        Some(
            self.field(&self.editor.field)[..self.editor.cursor]
                .encode_utf16()
                .count(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ime_offsets_are_utf16_not_bytes() {
        let s = "目录😀中文";
        assert_eq!(&s[convert(s, 2..4)], "😀");
        assert_eq!(utf(s, convert(s, 1..5)), 1..5);
        assert_eq!(byte(s, 100), s.len());
        assert!(s.is_char_boundary(byte(s, 3)));
    }
}
