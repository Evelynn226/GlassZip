//! Local file and destination chooser. Shell extensions never block GPUI's event loop.
use super::*;
#[derive(Default)]
pub struct Picker {
    pub kind: String,
    pub previous: &'static str,
    pub dir: PathBuf,
    pub address: String,
    pub name: String,
    pub creating: bool,
    pub entries: Vec<(bool, String)>,
    pub selection: BTreeSet<usize>,
    pub anchor: usize,
    pub loading: bool,
    pub error: String,
    pub shortcuts: Vec<(String, PathBuf)>,
    pub all: bool,
}
fn shortcuts() -> Vec<(String, PathBuf)> {
    use windows_sys::Win32::UI::Shell::*;
    let mut list = vec![];
    for (name, id) in [
        ("桌面", FOLDERID_Desktop),
        ("下载", FOLDERID_Downloads),
        ("文档", FOLDERID_Documents),
        ("图片", FOLDERID_Pictures),
    ] {
        let mut raw = std::ptr::null_mut();
        if unsafe {
            SHGetKnownFolderPath(
                &id,
                KF_FLAG_DONT_VERIFY as u32,
                std::ptr::null_mut(),
                &mut raw,
            )
        } >= 0
            && !raw.is_null()
        {
            let s = unsafe { windows_core::PWSTR(raw).to_string() };
            unsafe { windows::Win32::System::Com::CoTaskMemFree(Some(raw.cast())) }
            if let Ok(s) = s {
                list.push((name.to_owned(), PathBuf::from(s)))
            }
        }
    }
    let mask = unsafe { windows_sys::Win32::Storage::FileSystem::GetLogicalDrives() };
    for i in 0..26 {
        if mask & (1 << i) != 0 {
            let drive = format!("{}:\\", (b'A' + i) as char);
            list.push((drive.clone(), drive.into()))
        }
    }
    list
}
pub type Listing = Vec<(bool, String)>;
fn scan(path: &Path, kind: &str, all: bool, create: bool) -> Result<Listing> {
    ensure!(path.is_absolute(), "请输入完整的文件夹路径");
    if create {
        fs::create_dir(path).context("新建文件夹失败")?
    }
    let mut list = Vec::new();
    for e in fs::read_dir(path).context("无法读取该文件夹")? {
        let Ok(e) = e else { continue };
        let name = e.file_name().to_string_lossy().into_owned();
        let dir = e
            .file_type()
            .is_ok_and(|t| t.is_dir() || t.is_symlink() && e.path().is_dir());
        if dir || matches!(kind, "files" | "output") || kind == "open" && (all || packed(&name)) {
            list.push((dir, name))
        }
    }
    list.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| model::natural(&a.1, &b.1)));
    Ok(list)
}
impl ZipApp {
    pub fn pick(&mut self, kind: &str) {
        if self.active.is_some() || self.ui.panel == "picker" {
            return;
        }
        let quick = shortcuts();
        let mut dir = if kind == "output" {
            Path::new(&self.form.output).parent()
        } else if kind == "batch" || kind == "dest" && self.browser.path.is_empty() {
            self.batch.paths.first().and_then(|s| Path::new(s).parent())
        } else if matches!(kind, "tree" | "dest") {
            Path::new(&self.parents.first().unwrap_or(&self.browser).path).parent()
        } else {
            None
        }
        .map(Path::to_path_buf)
        .unwrap_or_default();
        if !dir.is_absolute() {
            dir = if self.picker.dir.is_absolute() {
                self.picker.dir.clone()
            } else {
                quick
                    .iter()
                    .find(|(k, _)| k == "下载")
                    .map(|e| e.1.clone())
                    .unwrap_or_else(|| env::var_os("USERPROFILE").unwrap_or_default().into())
            }
        }
        self.picker = Picker {
            kind: kind.into(),
            previous: self.ui.panel,
            shortcuts: quick,
            name: if kind == "output" {
                base(&self.form.output).to_owned()
            } else {
                String::new()
            },
            ..Default::default()
        };
        self.panel("picker");
        self.browse(dir, false)
    }
    fn browse(&mut self, dir: PathBuf, create: bool) {
        self.edit("");
        self.ui.scroll = 0.;
        let p = &mut self.picker;
        p.selection.clear();
        p.anchor = 0;
        p.error.clear();
        p.entries.clear();
        p.loading = true;
        p.dir = dir.clone();
        p.address = dir.to_string_lossy().into_owned();
        self.ticket += 1;
        let (ticket, tx, kind, all) = (self.ticket, self.tx.clone(), p.kind.clone(), p.all);
        thread::spawn(move || {
            let result = scan(&dir, &kind, all, create);
            let _ = tx.try_send(Msg::Scanned(ticket, result));
        });
    }
    pub fn back_picker(&mut self) {
        self.ticket += 1;
        let prev = self.picker.previous;
        self.picker.entries.clear();
        self.panel(prev);
        if self.quit_after && matches!(self.picker.kind.as_str(), "dest" | "batch") {
            self.close()
        }
    }
    pub fn pick_row(&mut self, i: usize, add: bool, shift: bool, enter: bool) -> Result<()> {
        let p = &mut self.picker;
        let Some((dir, name)) = p.entries.get(i) else {
            return Ok(());
        };
        if *dir && enter {
            let path = p.dir.join(name);
            self.browse(path, false);
            return Ok(());
        }
        if !add || !matches!(p.kind.as_str(), "open" | "files" | "dir") {
            p.selection.clear()
        }
        if shift && matches!(p.kind.as_str(), "open" | "files" | "dir") {
            p.selection.extend(p.anchor.min(i)..=p.anchor.max(i))
        } else {
            if !p.selection.insert(i) {
                p.selection.remove(&i);
            }
            p.anchor = i
        }
        if !*dir && p.kind == "output" && !p.creating {
            p.name = name.clone()
        }
        if enter {
            self.pick_action("accept", "")?
        }
        Ok(())
    }
    pub fn pick_action(&mut self, op: &str, arg: &str) -> Result<()> {
        let p = &mut self.picker;
        let dir = p.dir.clone();
        let kind = p.kind.clone();
        match op {
            "shortcut" => {
                let path = p.shortcuts[arg.parse::<usize>()?].1.clone();
                self.browse(path, false)
            }
            "upDir" => {
                if let Some(parent) = dir.parent() {
                    self.browse(parent.to_owned(), false)
                }
            }
            "filter" => {
                p.all = !p.all;
                self.browse(dir, false)
            }
            "mkdir" => {
                p.creating = !p.creating;
                p.name = if !p.creating && kind == "output" {
                    base(&self.form.output).into()
                } else {
                    String::new()
                };
                if p.creating {
                    self.edit("name")
                }
            }
            "go" | "accept" => {
                let address = PathBuf::from(p.address.trim().trim_matches('"'));
                if op == "go" || address != dir {
                    if matches!(kind.as_str(), "open" | "files") && address.is_file() {
                        self.panel(self.picker.previous);
                        self.chosen(&kind, vec![address.to_string_lossy().into_owned()])
                    } else {
                        self.browse(address, false)
                    }
                    return Ok(());
                }
                ensure!(!p.loading, "请等待目录读取完成");
                let name = p.name.trim();
                if p.creating || kind == "output" {
                    ensure!(
                        !name.is_empty()
                            && Path::new(name).file_name().is_some_and(|s| s == name)
                            && !name.contains(['\\', '/', ':']),
                        "请输入有效的名称"
                    );
                }
                if p.creating {
                    let next = dir.join(name);
                    p.creating = false;
                    p.name = if kind == "output" {
                        base(&self.form.output).into()
                    } else {
                        String::new()
                    };
                    self.browse(next, true);
                    return Ok(());
                }
                let mut paths: Vec<_> = p
                    .selection
                    .iter()
                    .filter_map(|i| p.entries.get(*i))
                    .map(|(_, name)| dir.join(name).to_string_lossy().into_owned())
                    .collect();
                match kind.as_str() {
                    "output" => {
                        let mut out = dir.join(name);
                        if ext(name) != self.form.format {
                            out.set_extension(&self.form.format);
                        }
                        paths = vec![out.to_string_lossy().into_owned()]
                    }
                    "open" | "files" => {
                        if paths.len() == 1 && p.entries[*p.selection.first().unwrap()].0 {
                            self.browse(PathBuf::from(&paths[0]), false);
                            return Ok(());
                        }
                        ensure!(!paths.is_empty(), "请选择文件");
                        ensure!(
                            p.selection.iter().all(|i| !p.entries[*i].0),
                            "请双击进入文件夹，或仅选择文件"
                        )
                    }
                    _ => {
                        if paths.is_empty() {
                            paths.push(dir.to_string_lossy().into_owned())
                        }
                    }
                }
                ensure!(p.error.is_empty(), "请选择可访问的文件夹");
                let previous = p.previous;
                p.entries.clear();
                self.panel(previous);
                self.chosen(&kind, paths)
            }
            _ => {}
        }
        Ok(())
    }
    pub fn picker_panel(&self, b: &mut Paint) -> f32 {
        let p = &self.picker;
        let kind = p.kind.as_str();
        let w = (self.ui.w - 48.).min(880.);
        let h = (self.ui.h - 40.).min(740.);
        let x = (self.ui.w - w) / 2.;
        let y = (self.ui.h - h) / 2.;
        let title = match kind {
            "dir" => "添加文件夹",
            "files" => "添加文件",
            "open" => "打开压缩包",
            "batch" => "分别解压到…",
            "tree" => "多级解压到…",
            "output" => "保存压缩包",
            _ => "解压到…",
        };
        b.card([x, y, w, h], 254, 18.);
        b.zone([x, y, w, h], "block", "");
        b.zone([x, y, w, 53.], "move", "");
        b.text([x + 23., y + 10., w - 90., 38.], title, 19., b.fg, -1, true);
        b.tool(
            [x + w - 53., y + 10., 35., 35.],
            "cancel",
            "\u{e711}",
            "关闭",
            false,
        );
        b.tool(
            [x + 19., y + 58., 37., 38.],
            "upDir",
            "\u{e74a}",
            "上一级",
            false,
        );
        b.input(
            self,
            [x + 66., y + 58., w - 265., 38.],
            "address",
            "输入文件夹路径",
        );
        b.btn([x + w - 188., y + 58., 64., 38.], "go", "转到", false);
        b.btn(
            [x + w - 116., y + 58., 96., 38.],
            "mkdir",
            if p.creating {
                "取消新建"
            } else {
                "新建文件夹"
            },
            false,
        );
        let name = p.creating || kind == "output";
        let area = [
            x + 155.,
            y + 112.,
            w - 174.,
            h - if name { 235. } else { 185. },
        ];
        let limit = (p.entries.len() as f32 * 37. - area[3]).max(0.);
        let mut sy = y + 112.;
        let side_h = (area[3] / p.shortcuts.len().max(1) as f32).clamp(24., 40.);
        for (i, (title, _)) in p.shortcuts.iter().enumerate() {
            if sy > area[1] + area[3] - side_h {
                break;
            }
            b.btn(
                [x + 20., sy, 117., side_h - 4.],
                &format!("shortcut:{i}"),
                title,
                false,
            );
            sy += side_h
        }
        b.bg(area, b.hover, 10.);
        b.region(area, |b| {
            if p.entries.is_empty() {
                b.text(
                    area,
                    if p.loading {
                        "正在读取目录…"
                    } else if !p.error.is_empty() {
                        &p.error
                    } else {
                        "此处没有匹配项"
                    },
                    14.,
                    b.soft,
                    0,
                    false,
                )
            }
            for (i, (dir, n)) in p
                .entries
                .iter()
                .enumerate()
                .skip((self.ui.scroll / 37.) as usize)
                .take((area[3] / 37.) as usize + 2)
            {
                let yy = area[1] + 37. * i as f32 - self.ui.scroll;
                let r = [area[0] + 4., yy + 1., area[2] - 15., 35.];
                let id = format!("pickrow:{i}");
                if p.selection.contains(&i) {
                    b.bg(r, b.active, 7.)
                } else if b.hot == id {
                    b.bg(r, b.hover, 7.)
                }
                let k = if *dir { "folder".into() } else { ext(n) };
                b.icon([r[0] + 9., yy + 5., 27., 27.], &k);
                b.label([r[0] + 47., yy, r[2] - 52., 37.], n);
                b.zone(r, &id, n)
            }
        });
        b.scroll(area, self.ui.scroll, limit, "panelScroll");
        if name {
            b.input(
                self,
                [x + 21., y + h - 110., w - 43., 38.],
                "name",
                if p.creating {
                    "新文件夹名称"
                } else {
                    "压缩包文件名"
                },
            )
        }
        if kind == "open" {
            b.btn(
                [x + 21., y + h - 56., 132., 37.],
                "filter",
                if p.all {
                    "所有文件"
                } else {
                    "仅压缩包"
                },
                true,
            )
        } else {
            b.small(
                [x + 21., y + h - 56., w - 273., 37.],
                if p.selection.is_empty() {
                    "双击进入文件夹，或在上方输入路径".into()
                } else {
                    format!("已选择 {} 项", p.selection.len())
                },
            )
        }
        b.btn(
            [x + w - 238., y + h - 56., 90., 37.],
            "cancel",
            "取消",
            false,
        );
        b.primary(
            [x + w - 137., y + h - 56., 116., 37.],
            "accept",
            if p.creating {
                "创建"
            } else {
                match kind {
                    "open" => "打开",
                    "files" | "dir" => "添加",
                    "output" => "确定",
                    _ => "解压到此处",
                }
            },
        );
        limit
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filter_and_create() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path();
        for name in ["a.txt", "b.7z.001", "c.ZIP", "d.part2.rar"] {
            fs::write(dir.join(name), [])?
        }
        scan(&dir.join("子目录"), "dest", false, true)?;
        assert_eq!(scan(dir, "dest", false, false)?, [(true, "子目录".into())]);
        assert_eq!(scan(dir, "open", false, false)?.len(), 4);
        assert_eq!(scan(dir, "files", false, false)?.len(), 5);
        assert!(scan(&dir.join("子目录"), "dest", false, true).is_err());
        Ok(())
    }
}
