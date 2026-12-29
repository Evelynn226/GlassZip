use super::*;
use archive::Entry;
pub fn defaults() -> Value {
    json!({
        "theme":"system", "spacePreview":true, "autoClose":true,
        "autoUpdateCheck":true, "showRecent":true, "gridView":false,
        "defaultView":"last", "autoFill":true, "tileSize":120,
        "glass":true, "frost":62, "refraction":67, "saturation":58,
        "tint":55, "hue":214, "wash":54,
        "font":"Microsoft YaHei UI", "size":14
    })
}
pub fn dark(p: &Value) -> bool {
    match get(p, "theme") {
        "dark" => true,
        "light" => false,
        _ => system::dark(),
    }
}
pub fn number(p: &Value, k: &str) -> f32 {
    p[k].as_f64().unwrap_or_default() as f32
}
pub fn base(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}
pub fn ext(path: &str) -> String {
    base(path)
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default()
}
pub fn packed(path: &str) -> bool {
    let e = ext(path);
    archive::EXT.contains(&e.as_str())
        || ((3..=8).contains(&e.len())
            && e.bytes().all(|b| b.is_ascii_digit())
            && path
                .rsplit_once('.')
                .is_some_and(|(p, _)| matches!(ext(p).as_str(), "zip" | "7z")))
}
pub fn photo(path: &str) -> bool {
    matches!(
        ext(path).as_str(),
        "png" | "jpeg" | "jpg" | "webp" | "gif" | "bmp" | "ico"
    )
}
pub fn readable(path: &str) -> bool {
    let suffix = ext(path);
    matches!(base(path).to_ascii_lowercase().as_str(),"readme"|"license"|"changelog"|"makefile"|"dockerfile"|"authors"|"notice")||
 "txt text md markdown mdx rst log json jsonc jsonl xml yaml yml toml ini conf cfg csv tsv sql htm html css scss js ts jsx tsx vue py rs go java c cpp h hpp cs bat cmd sh ps1 env properties srt vtt tex docx odt".split_whitespace().any(|s|s==suffix)
}
pub fn bytes(n: u64) -> String {
    if n < 1024 {
        return format!("{n} B");
    }
    let mut a = n as f64;
    let mut i = 0;
    while a >= 1024. && i < 5 {
        a /= 1024.;
        i += 1
    }
    format!("{a:.1} {}", ["B", "KB", "MB", "GB", "TB", "PB"][i])
}
#[derive(Default, Clone, PartialEq, Debug)]
pub struct Place {
    pub folder: String,
    pub query: String,
    pub scroll: f32,
}
#[derive(Default)]
pub struct Browser {
    pub path: String,
    pub key: String,
    pub secret: String,
    pub bytes: u64,
    pub all: Vec<Entry>,
    pub rows: Vec<Entry>,
    pub place: Place,
    pub back: Vec<Place>,
    pub forward: Vec<Place>,
    pub sort: String,
    pub reverse: bool,
    pub selected: BTreeSet<usize>,
    pub current: Option<usize>,
    pub anchor: Option<usize>,
}
impl Browser {
    pub fn rebuild(&mut self) {
        let prefix = if self.place.folder.is_empty() {
            String::new()
        } else {
            format!("{}/", self.place.folder)
        };
        let query = self.place.query.trim().to_lowercase();
        let mut rows = HashMap::new();
        for e in &self.all {
            let Some(tail) = e.path.strip_prefix(&prefix) else {
                continue;
            };
            if tail.is_empty() {
                continue;
            }
            if query.is_empty()
                && let Some((dir, _)) = tail.split_once('/')
            {
                let path = format!("{prefix}{dir}");
                rows.entry(path.clone()).or_insert_with(|| Entry {
                    path,
                    size: 0,
                    dir: true,
                    modified: String::new(),
                    method: String::new(),
                    encrypted: false,
                });
            } else if query.is_empty() || tail.to_lowercase().contains(&query) {
                rows.insert(e.path.clone(), e.clone());
            }
        }
        self.rows = rows.into_values().collect();
        self.rows.sort_by(|a, b| {
            b.dir.cmp(&a.dir).then_with(|| {
                let order = match self.sort.as_str() {
                    "size" => a.size.cmp(&b.size),
                    "method" => a.method.cmp(&b.method),
                    "time" => a.modified.cmp(&b.modified),
                    _ => std::cmp::Ordering::Equal,
                }
                .then_with(|| natural(&a.path, &b.path));
                if self.reverse { order.reverse() } else { order }
            })
        });
        self.selected.clear();
        self.current = None;
        self.anchor = None
    }
    pub fn navigate(&mut self, folder: String) {
        self.back.push(std::mem::replace(
            &mut self.place,
            Place {
                folder,
                ..Default::default()
            },
        ));
        self.forward.clear();
        self.rebuild()
    }
    pub fn travel(&mut self, forward: bool) -> bool {
        let (from, to) = if forward {
            (&mut self.forward, &mut self.back)
        } else {
            (&mut self.back, &mut self.forward)
        };
        if let Some(next) = from.pop() {
            to.push(std::mem::replace(&mut self.place, next));
            self.rebuild();
            true
        } else {
            false
        }
    }
    pub fn select(&mut self, i: usize, ctrl: bool, shift: bool) {
        if i >= self.rows.len() {
            return;
        }
        if !ctrl {
            self.selected.clear()
        }
        if shift {
            let start = self.anchor.unwrap_or(0);
            self.selected.extend(start.min(i)..=start.max(i))
        } else {
            self.anchor = Some(i);
            if !self.selected.insert(i) {
                self.selected.remove(&i);
            }
        }
        self.current = Some(i)
    }
    pub fn items(&self) -> Vec<String> {
        self.selected
            .iter()
            .map(|&i| self.rows[i].path.clone())
            .collect()
    }
}
pub fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering::*;
    let (mut x, mut y) = (a.as_bytes(), b.as_bytes());
    while !x.is_empty() && !y.is_empty() {
        if x[0].is_ascii_digit() && y[0].is_ascii_digit() {
            let split = |v: &[u8]| v.iter().take_while(|c| c.is_ascii_digit()).count();
            let (i, j) = (split(x), split(y));
            let order = i.cmp(&j).then_with(|| x[..i].cmp(&y[..j]));
            if order != Equal {
                return order;
            }
            x = &x[i..];
            y = &y[j..];
        } else {
            let c = x[0].to_ascii_lowercase().cmp(&y[0].to_ascii_lowercase());
            if c != Equal {
                return c;
            }
            x = &x[1..];
            y = &y[1..]
        }
    }
    x.len().cmp(&y.len()).then_with(|| a.cmp(b))
}
#[derive(Default)]
pub struct Form {
    pub sources: Vec<String>,
    pub output: String,
    pub format: String,
    pub method: String,
    pub level: u8,
    pub hide: bool,
    pub encrypt: bool,
    pub pass: String,
    pub confirm: String,
    pub remember: bool,
    pub label: String,
    pub edit: u64,
    pub delete_confirm: Option<(u64, Instant)>,
    pub vault: Vec<Value>,
    pub reveal: bool,
    pub offset: usize,
}
impl Form {
    pub fn add(&mut self, files: Vec<String>) {
        for file in files {
            if !self.sources.contains(&file) {
                self.sources.push(file)
            }
        }
        if self.output.is_empty()
            && let Some(src) = self.sources.first()
        {
            self.output = Path::new(src)
                .with_extension(&self.format)
                .to_string_lossy()
                .into_owned()
        }
    }
    pub fn change(&mut self, fmt: &str) {
        self.format = fmt.into();
        self.method = if fmt == "zip" { "Deflate" } else { "ZSTD" }.into();
        if !self.output.is_empty() {
            self.output = Path::new(&self.output)
                .with_extension(fmt)
                .to_string_lossy()
                .into_owned()
        }
    }
    pub fn request(&self) -> Result<Value> {
        ensure!(!self.sources.is_empty(), "请添加文件或文件夹");
        let out = self.output.trim();
        ensure!(
            Path::new(out).is_absolute() && ext(out) == self.format,
            "请选择以 .{} 结尾的完整保存路径",
            self.format
        );
        ensure!(
            !self.encrypt || !self.pass.is_empty() && self.pass == self.confirm,
            "请两次输入相同的密码"
        );
        Ok(
            json!({"op":"pack","inputs":self.sources,"output":out,"format":self.format,"method":self.method,"level":self.level,"hide":self.hide,"password":if self.encrypt{&self.pass}else{""},"remember":self.encrypt&&self.remember,"saveLabel":base(out),"saveKey":out}),
        )
    }
}
#[derive(Default)]
pub struct Batch {
    pub paths: Vec<String>,
    pub folder: String,
    pub index: usize,
    pub errors: Vec<String>,
}
#[derive(Default)]
pub struct Preview {
    pub path: String,
    pub info: String,
    pub pic: Option<Pic>,
    pub aspect: f32,
    pub zoom: f32,
    pub offset: [f32; 2],
    pub text: String,
    pub lines: Vec<String>,
    pub cols: usize,
}
impl Preview {
    pub fn wrap(&mut self, cols: usize) {
        if cols == self.cols {
            return;
        }
        self.cols = cols;
        self.lines.clear();
        for line in self.text.lines() {
            let mut buf = String::new();
            let mut n = 0;
            for ch in line.chars() {
                let w = if ch == '\t' {
                    4
                } else if ch.is_ascii() {
                    1
                } else {
                    2
                };
                if n + w > cols {
                    self.lines.push(std::mem::take(&mut buf));
                    n = 0
                }
                if ch == '\t' {
                    buf.push_str("    ")
                } else {
                    buf.push(ch)
                }
                n += w
            }
            self.lines.push(buf)
        }
    }
}
#[derive(Default, Clone, Copy)]
pub struct Layout {
    pub area: Rect,
    pub cols: usize,
    pub step: f32,
    pub unit: f32,
    pub limit: f32,
}
impl Layout {
    pub fn new(w: f32, h: f32, grid: bool, tile: f32, n: usize) -> Self {
        let top = if grid { 194. } else { 226. };
        let area = [32., top, w - 64., (h - top - 88.).max(1.)];
        let cols = if grid {
            (((area[2] - 12.) / (tile + 36.)).floor() as usize).max(1)
        } else {
            1
        };
        let step = if grid { tile + 53. } else { 41. };
        let unit = (area[2] - 12.) / cols as f32;
        Self {
            area,
            cols,
            step,
            unit,
            limit: (n.div_ceil(cols) as f32 * step + 12. - area[3]).max(0.),
        }
    }
    pub fn cell(self, i: usize, scroll: f32) -> Rect {
        let x = self.area[0] + 8. + (i % self.cols) as f32 * self.unit;
        let y = self.area[1] + 6. + (i / self.cols) as f32 * self.step - scroll;
        [x, y, self.unit - 8., self.step - 4.]
    }
    pub fn visible(&self, n: usize, scroll: f32) -> std::ops::Range<usize> {
        let start = (scroll / self.step) as usize * self.cols;
        start.min(n)..(start + ((self.area[3] / self.step).ceil() as usize + 2) * self.cols).min(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn page() -> Browser {
        let mut b = Browser::default();
        for name in [
            "项目/a.txt",
            "项目/子目录/b.txt",
            "10.7z",
            "2.zip",
            "3.TXT",
            "3a.txt",
            "4.jpg",
        ] {
            b.all.push(Entry {
                path: name.into(),
                dir: false,
                encrypted: false,
                size: 1,
                method: String::new(),
                modified: String::new(),
            })
        }
        b.rebuild();
        b
    }
    #[test]
    fn implicit_folders_and_history() {
        let mut b = page();
        assert!(b.rows[0].dir);
        assert_eq!(b.rows[1].path, "2.zip");
        assert_eq!(b.rows.last().unwrap().path, "10.7z");
        b.place.scroll = 50.;
        b.navigate("项目".into());
        assert_eq!(b.rows.len(), 2);
        b.place.query = "b.TXT".into();
        b.rebuild();
        assert_eq!(b.rows[0].path, "项目/子目录/b.txt");
        b.navigate("项目/子目录".into());
        assert!(b.travel(false));
        assert_eq!(b.place.query, "b.TXT");
        assert!(b.travel(true));
        assert_eq!(b.place.folder, "项目/子目录");
        b.travel(false);
        b.travel(false);
        assert_eq!(b.place.scroll, 50.);
        b.navigate("项目".into());
        assert!(!b.travel(true))
    }
    #[test]
    fn multiselect_and_rebuild() {
        let mut b = page();
        b.select(1, false, false);
        b.select(4, false, true);
        assert_eq!(b.selected.len(), 4);
        b.select(2, true, false);
        assert_eq!(b.items(), ["2.zip", "3a.txt", "4.jpg"]);
        b.rebuild();
        assert!(b.selected.is_empty() && b.current.is_none());
    }
    #[test]
    fn virtual_layout_keeps_last_row_reachable() {
        for grid in [true, false] {
            for tile in [72., 156., 264.] {
                for n in [0, 1, 4, 10, 100_001] {
                    let l = Layout::new(998., 712., grid, tile, n);
                    let shown = l.visible(n, l.limit);
                    assert_eq!(shown.end, n);
                    assert!(shown.len() < 128);
                    if n > 0 {
                        let [_, y, _, h] = l.cell(n - 1, l.limit);
                        assert!(y + h <= l.area[1] + l.area[3] + 1.)
                    }
                }
            }
        }
    }
    #[test]
    fn pack_form_validates_and_never_sends_disabled_password() {
        let mut f = Form {
            level: 5,
            ..Default::default()
        };
        f.change("7z");
        f.add(vec![r"D:\测试\说明.txt".into(); 2]);
        assert_eq!(f.sources.len(), 1);
        assert_eq!(f.request().unwrap()["method"], "ZSTD");
        f.change("zip");
        f.encrypt = true;
        f.pass = "临时口令".into();
        assert!(f.request().is_err());
        f.confirm = f.pass.clone();
        f.remember = true;
        let v = f.request().unwrap();
        assert_eq!(v["output"], r"D:\测试\说明.zip");
        assert_eq!(v["method"], "Deflate");
        assert_eq!(v["remember"], true);
        f.encrypt = false;
        let v = f.request().unwrap();
        assert_eq!(v["password"], "");
        assert_eq!(v["remember"], false)
    }
    #[test]
    fn formats_and_view_preferences() {
        for path in ["abc.part01.RAR", "x.7z.001", "b.ZIP.010", "6.tar.gz"] {
            assert!(packed(path))
        }
        assert!(!packed("abc.001"));
        assert!(!packed("image.zip.txt"));
        assert!(photo("a.JPeg"));
        assert!(readable("a/README"));
        assert!(readable("说明.DOCX"));
        assert_eq!(defaults()["spacePreview"], true);
    }
}
