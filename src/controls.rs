use super::*;
impl ZipApp {
    pub fn choose(&mut self, paths: Vec<String>) {
        match paths.len() {
            0 => {}
            1 => self.submit(json!({"op":"list","path":paths[0]})),
            _ => {
                self.batch.paths = paths;
                self.panel("multi")
            }
        }
    }
    pub fn pack(&mut self, paths: Vec<String>) {
        self.form = Form {
            level: 5,
            hide: true,
            ..Default::default()
        };
        self.form.change("7z");
        self.form.add(paths);
        self.panel("pack")
    }
    pub fn home(&mut self, w: &mut Window, cx: &mut Cx<Self>) {
        self.clear_images(w, cx);
        self.browser = Browser::default();
        self.parents.clear();
        self.layers.clear();
        self.quit_after = false;
        self.panel("")
    }
    fn parent(&mut self, w: &mut Window, cx: &mut Cx<Self>) {
        if let Some(page) = self.parents.pop() {
            self.clear_images(w, cx);
            self.layers.pop();
            self.browser = page
        }
    }
    pub fn chosen(&mut self, kind: &str, files: Vec<String>) {
        match kind {
            "open" => self.choose(files),
            "files" | "dir" => self.form.add(files),
            "output" => self.form.output = files[0].clone(),
            "batch" => {
                let groups =
                    archive::distinct(self.batch.paths.iter().map(PathBuf::from).collect());
                self.batch = Batch {
                    paths: groups
                        .iter()
                        .map(|p| p.to_string_lossy().into_owned())
                        .collect(),
                    folder: files[0].clone(),
                    ..Default::default()
                };
                if let Some(p) = self.batch.paths.first() {
                    self.submit(json!({"op":"extract","path":p,"folder":files[0],"items":[],"separate":true}))
                }
            }
            _ => self.extract(kind, Some(files[0].clone())),
        }
    }
    fn extract(&mut self, kind: &str, mut folder: Option<String>) {
        let b = &self.browser;
        let path = if b.path.is_empty() {
            self.batch.paths.first().cloned().unwrap_or_default()
        } else {
            b.path.clone()
        };
        if path.is_empty()
            || kind == "delete" && (!self.parents.is_empty() || !b.selected.is_empty())
            || kind == "tree" && !b.selected.is_empty()
        {
            return;
        }
        if folder.is_none()
            && let Some(root) = self.parents.first()
        {
            folder = Path::new(&root.path)
                .parent()
                .map(|p| p.to_string_lossy().into_owned());
        }
        self.submit(json!({"op":"extract","path":path,"folder":folder,"items":b.items(),"smart":kind=="smart"&&b.selected.is_empty(),"delete":kind=="delete","tree":kind=="tree","password":b.secret}))
    }
    fn vault(&mut self, v: Value) -> Result<()> {
        let result = vault::request(&system::data()?, &v)?;
        if result["type"] == "filled" {
            self.form.pass = get(&result, "password").to_string();
            if self.ui.panel == "pack" {
                self.form.confirm = self.form.pass.clone()
            }
            self.edit("pass")
        } else {
            self.form.vault = result["items"].as_array().cloned().unwrap_or_default()
        }
        Ok(())
    }
    fn vault_list(&mut self, key: &str) {
        if let Err(e) = self.vault(json!({"op":"vaultList","key":key})) {
            self.note(format!("{e:#}"))
        }
    }
    pub fn prompt(&mut self, v: Value) {
        let retry = !get(&v, "password").is_empty();
        let key = if v["child"] == true {
            get(&v, "key")
        } else if get(&v, "path") == self.browser.path {
            &self.browser.key
        } else {
            get(&v, "path")
        }
        .to_owned();
        self.panel("password");
        self.form = Form {
            remember: v["remember"] == true,
            ..Default::default()
        };
        self.vault_list(&key);
        if !retry
            && self.prefs["autoFill"] == true
            && let Some(entry) = self.form.vault.iter().find(|e| e["matched"] == true)
        {
            let fill = json!({"op":"vaultFill","id":entry["id"]});
            if let Err(e) = self.vault(fill) {
                self.note(e.to_string())
            }
        }
        self.pending = v;
        self.pending["saveKey"] = json!(key);
        self.edit("pass")
    }
    fn retry(&mut self) {
        if self.form.pass.is_empty() {
            self.note("请输入密码");
            return;
        }
        let mut v = std::mem::take(&mut self.pending);
        v["password"] = json!(self.form.pass);
        v["remember"] = json!(self.form.remember);
        v["saveLabel"] = json!(base(get(&v, "path")));
        self.form = Form::default();
        if v["op"] == "drag" {
            self.browser.secret = get(&v, "password").into();
            self.panel("");
            self.note("密码已填入，请重新拖动")
        } else {
            self.submit(v)
        }
    }
    fn open_row(&mut self, i: usize, only_preview: bool) {
        let b = &self.browser;
        let Some(e) = b.rows.get(i) else { return };
        if e.dir {
            if !only_preview {
                self.browser.navigate(e.path.clone())
            }
            return;
        }
        let op = if packed(&e.path) && !only_preview {
            if self.parents.len() >= 8 {
                self.note("最多同时打开 8 层内嵌压缩包");
                return;
            }
            "nested"
        } else if photo(&e.path) || readable(&e.path) {
            "preview"
        } else {
            self.note("此文件无法直接预览，请解压后打开");
            return;
        };
        self.submit(json!({"op":op,"item":e.path,"path":b.path,"password":b.secret}))
    }
    fn shift_preview(&mut self, forward: bool) {
        let rows = &self.browser.rows;
        let Some(i) = rows.iter().position(|r| r.path == self.preview.path) else {
            return;
        };
        for step in 1..rows.len() {
            let n = if forward {
                (i + step) % rows.len()
            } else {
                (i + rows.len() - step) % rows.len()
            };
            let r = &rows[n];
            if !r.dir && (photo(&r.path) || readable(&r.path)) {
                self.browser.select(n, false, false);
                self.reveal_row(n);
                self.open_row(n, true);
                break;
            }
        }
    }
    fn reveal_row(&mut self, i: usize) {
        let l = self.ui.layout;
        let y = (i / l.cols.max(1)) as f32 * l.step;
        let scroll = &mut self.browser.place.scroll;
        *scroll = scroll
            .min(y)
            .max(y + l.step + 12. - l.area[3])
            .clamp(0., l.limit);
    }
    fn dismiss(&mut self, w: &mut Window, cx: &mut Cx<Self>) {
        if !self.ui.menu.is_empty() {
            self.close_menu();
            return;
        }
        match self.ui.panel {
            "busy" | "opening" => {
                if let Some(stop) = &self.active {
                    stop.store(true, Ordering::Relaxed)
                }
                return;
            }
            "picker" => {
                self.back_picker();
                return;
            }
            "preview" => self.clear_preview(w, cx),
            "password" => {
                self.layers.truncate(self.parents.len());
                self.pending = Value::Null;
                self.batch = Batch::default()
            }
            "error" if self.after == "pack" => {
                self.after = "";
                self.panel("pack");
                return;
            }
            "" => {
                self.browser.selected.clear();
                return;
            }
            _ => {}
        }
        self.form = Form::default();
        if self.compact || self.quit_after {
            self.close()
        } else {
            self.panel("")
        }
    }
    fn zoom(&mut self, step: f32) {
        let p = &mut self.preview;
        p.zoom = if step == 0. {
            1.
        } else {
            (p.zoom * 1.2f32.powf(step)).clamp(0.2, 8.)
        };
        if step == 0. {
            p.offset = [0.; 2]
        }
    }
    pub fn menu(&mut self, k: &str, x: f32, y: f32) {
        self.ui.menu = k.into();
        self.ui.menu_skip = 0;
        self.ui.menu_at = [x, y];
    }
    fn settings(&mut self, tab: &'static str) {
        self.form = Form::default();
        self.panel(tab);
        self.after = "";
        if tab == "vault" {
            self.vault_list("")
        }
        if tab == "versions" {
            self.announce = false;
        }
    }
    fn reload_history(&mut self) {
        self.recent = if self.prefs["showRecent"] == true {
            system::data()
                .ok()
                .map(|d| read_json(d.join("recent.json")))
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default()
        } else {
            vec![]
        }
    }
    pub fn act(&mut self, id: &str, w: &mut Window, cx: &mut Cx<Self>) {
        if let Err(e) = self.action(id, w, cx) {
            self.note(format!("{e:#}"))
        }
        cx.notify()
    }
    fn action(&mut self, id: &str, w: &mut Window, cx: &mut Cx<Self>) -> Result<()> {
        let (op, arg) = id.split_once(':').unwrap_or((id, ""));
        let idx = arg.parse::<usize>().unwrap_or_default();
        match op {
            "go" | "mkdir" | "upDir" | "accept" | "shortcut" | "filter" => {
                self.pick_action(op, arg)?
            }
            "quit" => self.close(),
            "move" => w.start_window_move(),
            "min" => w.minimize_window(),
            "max" if !self.compact => w.zoom_window(),
            "cancel" => self.dismiss(w, cx),
            "home" => self.home(w, cx),
            "open" | "files" | "dir" | "dest" | "output" | "batch" | "tree" => self.pick(op),
            "new" => self.pack(vec![]),
            "many" => {
                let paths = std::mem::take(&mut self.batch.paths);
                self.pack(paths)
            }
            "remove" => {
                if idx < self.form.sources.len() {
                    self.form.sources.remove(idx);
                    if self.form.sources.is_empty() {
                        self.form.output.clear()
                    }
                    self.form.offset = self
                        .form
                        .offset
                        .min(self.form.sources.len().saturating_sub(3))
                }
            }
            "format" => self.form.change(arg),
            "method" => self.form.method = arg.into(),
            "level" => self.form.level = idx as u8,
            "hide" => self.form.hide = !self.form.hide,
            "remember" => self.form.remember = !self.form.remember,
            "revealPass" => self.form.reveal = !self.form.reveal,
            "encrypt" => {
                self.form.encrypt = !self.form.encrypt;
                self.form.pass.clear();
                self.form.confirm.clear();
                self.form.remember = false;
                if self.form.encrypt {
                    self.vault_list("");
                    self.edit("pass");
                    self.ui.scroll = (679. - (self.ui.h - 20.)).max(0.)
                }
            }
            "compress" => self.submit(self.form.request()?),
            "retry" => self.retry(),
            "vaultSave" | "vaultDelete" => {
                let edit = op == "vaultSave";
                let key = if edit { self.form.edit } else { arg.parse()? };
                if !edit
                    && !self.form.delete_confirm.is_some_and(|(id, t)| {
                        id == key && t.elapsed() < Duration::from_millis(3500)
                    })
                {
                    self.form.delete_confirm = Some((key, Instant::now()));
                    return Ok(());
                }
                self.form.delete_confirm = None;
                self.vault(
                    json!({"op":op,"id":key,"label":self.form.label,"password":self.form.pass}),
                )?;
                self.form.edit = 0;
                self.form.label.clear();
                self.form.pass.clear();
                self.form.reveal = false;
                self.edit("");
                self.note(if edit {
                    "密码已保存"
                } else {
                    "已删除密码"
                })
            }
            "vaultEdit" | "fill" => {
                let key = arg.parse::<u64>()?;
                self.vault(json!({"op":"vaultFill","id":key}))?;
                if op == "vaultEdit" {
                    self.form.edit = key;
                    self.form.label = self
                        .form
                        .vault
                        .iter()
                        .find(|v| v["id"] == key)
                        .map_or(String::new(), |v| get(v, "label").into());
                    self.ui.scroll = 0.
                }
            }
            "clearEdit" => self.settings("vault"),
            "settings" => self.settings("settings"),
            "vault" => self.settings("vault"),
            "versions" => self.settings("versions"),
            "reset" => {
                self.prefs = defaults();
                self.reload_history();
                self.apply()
            }
            "toggle" => {
                self.prefs[arg] = json!(self.prefs[arg] != true);
                if arg == "showRecent" {
                    self.reload_history()
                }
                if arg == "autoUpdateCheck" && self.prefs[arg] == false {
                    self.announce = false;
                }
                self.apply()
            }
            "theme" | "defaultView" | "font" => {
                self.prefs[op] = json!(arg);
                self.apply()
            }
            "size" => {
                self.prefs["size"] = json!(idx.clamp(12, 20));
                self.save()
            }
            "shell" | "defaults" => {
                if op == "shell" {
                    system::integrate(!self.registered)?
                } else {
                    if !self.registered {
                        system::integrate(true)?
                    }
                    system::defaults()?
                }
                self.registered = system::registered();
                self.note("系统设置已更新")
            }
            "check" => self.check_update(false),
            "project" => cx.open_url(update::HOME),
            "release" => {
                self.announce = false;
                cx.open_url(update::RELEASES)
            }
            "later" => self.announce = false,
            "archive" => {
                if let Some(file) = self.recent.get(idx) {
                    self.submit(json!({"op":"list","path":file["path"]}))
                }
            }
            "forget" => {
                if let Some(f) = self.recent.get(idx) {
                    self.history(json!({"path":f["path"],"remove":true}))
                }
            }
            "clear" => self.history(json!({})),
            "smart" | "delete" => self.extract(op, None),
            "sort" => {
                let b = &mut self.browser;
                b.reverse = b.sort == arg && !b.reverse;
                b.sort = arg.into();
                b.rebuild()
            }
            "view" => {
                self.prefs["gridView"] = json!(arg == "grid");
                self.browser.place.scroll = 0.;
                self.save()
            }
            "bigger" | "smaller" => self.change_tile(if op == "bigger" { 12. } else { -12. }),
            "up" => {
                let b = &mut self.browser;
                if !b.place.query.is_empty() {
                    b.place.query.clear();
                    b.rebuild()
                } else if b.place.folder.is_empty() {
                    self.parent(w, cx)
                } else {
                    let p = b
                        .place
                        .folder
                        .rsplit_once('/')
                        .map_or("", |v| v.0)
                        .to_owned();
                    b.navigate(p)
                }
            }
            "back" => {
                if !self.browser.travel(false) {
                    self.parent(w, cx)
                }
            }
            "forward" => {
                self.browser.travel(true);
            }
            "parent" => self.parent(w, cx),
            "folder" => self.browser.navigate(arg.into()),
            "clearQuery" => {
                self.browser.place.query.clear();
                self.browser.place.scroll = 0.;
                self.browser.rebuild()
            }
            "prev" | "next" => self.shift_preview(op == "next"),
            "zoom" => self.zoom(arg.parse()?),
            "viewSaved" => {
                self.quit_after = false;
                self.submit(json!({"op":"list","path":self.result.0}))
            }
            "reveal" => {
                let path = Path::new(&self.result.0);
                let dir = if path.is_dir() {
                    path
                } else {
                    path.parent().context("无法定位文件夹")?
                };
                ensure!(dir.is_absolute() && dir.is_dir(), "文件夹不存在");
                Command::new("explorer.exe").arg(dir).spawn()?;
            }
            "copyText" => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(self.preview.text.clone()));
                self.note("已复制全文")
            }
            "openRow" => {
                if let Some(i) = self.browser.current {
                    self.open_row(i, false)
                }
            }
            "all" => self.browser.selected = (0..self.browser.rows.len()).collect(),
            _ => {}
        }
        Ok(())
    }
    fn change_tile(&mut self, n: f32) {
        self.prefs["tileSize"] = json!((self.tile() + n).clamp(72., 264.) as i32);
        self.save()
    }
    pub fn drop_paths(&mut self, p: &ExternalPaths) {
        if self.compact || self.active.is_some() || self.pending["op"] == "drag" {
            return;
        }
        let paths: Vec<_> = p
            .paths()
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        if self.ui.panel == "pack" {
            self.edit("");
            self.form.add(paths)
        } else if self.ui.panel.is_empty() {
            if paths.iter().all(|p| packed(p) && !Path::new(p).is_dir()) {
                self.choose(paths)
            } else {
                self.pack(paths)
            }
        }
    }
}

impl ZipApp {
    pub fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Cx<Self>) {
        let k = e.keystroke.key.as_str();
        let m = e.keystroke.modifiers;
        if self.ui.menu == "font" {
            match k {
                "escape" => self.close_menu(),
                "up" | "down" if self.editor.marked.is_none() => {
                    self.fonts.step(if k == "up" { -1 } else { 1 })
                }
                "enter" if self.editor.marked.is_none() && !e.is_held => {
                    if let Some(choice) = self.fonts.selected().map(|name| format!("font:{name}")) {
                        self.close_menu();
                        self.act(&choice, w, cx)
                    }
                }
                "tab" => self.close_menu(),
                _ => {
                    self.edit_key(e, w, cx);
                    return;
                }
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if !self.ui.menu.is_empty() {
            if k == "escape" {
                self.close_menu();
                cx.notify()
            }
            return;
        }
        if self.edit_key(e, w, cx) {
            return;
        }
        if k == "escape" {
            self.act("cancel", w, cx);
            return;
        }
        if self.ui.panel == "picker" {
            match k {
                "enter" if !e.is_held => self.act("accept", w, cx),
                "backspace" => self.act("upDir", w, cx),
                "up" | "down" if !self.picker.entries.is_empty() => {
                    let i = self.picker.selection.first().map_or(0, |i| {
                        if k == "up" {
                            i.saturating_sub(1)
                        } else {
                            (i + 1).min(self.picker.entries.len() - 1)
                        }
                    });
                    let _ = self.pick_row(i, false, m.shift, false);
                    self.ui.scroll = (37. * i as f32 - 100.).clamp(0., self.ui.limit);
                    cx.notify()
                }
                _ => {}
            }
            return;
        }
        if self.ui.panel == "preview" {
            match k {
                "left" => self.shift_preview(false),
                "right" => self.shift_preview(true),
                "space" if !e.is_held && self.prefs["spacePreview"] == true => self.dismiss(w, cx),
                "down" | "pagedown" => {
                    self.ui.scroll = (self.ui.scroll
                        + if k == "down" { 28. } else { self.ui.h - 140. })
                    .min(self.ui.limit)
                }
                "up" | "pageup" => {
                    self.ui.scroll =
                        (self.ui.scroll - if k == "up" { 28. } else { self.ui.h - 140. }).max(0.)
                }
                "c" if m.control => self.act("copyText", w, cx),
                _ => {}
            }
            cx.notify();
            return;
        }
        if !self.ui.panel.is_empty() {
            if k == "enter" && !e.is_held {
                match self.ui.panel {
                    "pack" => self.act("compress", w, cx),
                    "password" => self.retry(),
                    "saved" | "error" => self.dismiss(w, cx),
                    _ => {}
                }
            }
            cx.notify();
            return;
        }
        if m.control {
            match k {
                "o" => self.act("open", w, cx),
                "n" => self.act("new", w, cx),
                "a" => self.act("all", w, cx),
                "f" if !self.browser.path.is_empty() => {
                    self.edit("query");
                    self.editor.anchor = 0;
                    cx.notify()
                }
                _ => {}
            }
            return;
        }
        if self.browser.path.is_empty() {
            return;
        }
        if m.alt {
            if matches!(k, "left" | "right") {
                self.act(if k == "left" { "back" } else { "forward" }, w, cx)
            }
            return;
        }
        let n = self.browser.rows.len();
        match k {
            "backspace" => self.act("up", w, cx),
            "enter" | "space"
                if !e.is_held && (k == "enter" || self.prefs["spacePreview"] == true) =>
            {
                if let Some(i) = self.browser.current {
                    self.open_row(i, k == "space")
                }
            }
            "up" | "down" | "left" | "right" | "home" | "end" if n > 0 => {
                let step = self.ui.layout.cols.max(1);
                let i = self
                    .browser
                    .current
                    .map_or(0, |i| match k {
                        "up" => i.saturating_sub(step),
                        "down" => i + step,
                        "left" => i.saturating_sub(1),
                        "right" => i + 1,
                        "home" => 0,
                        _ => n - 1,
                    })
                    .min(n - 1);
                self.browser.select(i, false, m.shift);
                self.reveal_row(i)
            }
            _ => {}
        }
        cx.notify()
    }
    pub fn wheel(&mut self, e: &gpui::ScrollEvent, _: &mut Window, cx: &mut Cx<Self>) {
        let d = f32::from(e.delta.pixel_delta(px(28.)).y);
        if d == 0. {
            return;
        }
        let pt = [e.position.x.into(), e.position.y.into()];
        let s = &mut self.ui;
        if s.menu == "font" {
            self.fonts.scroll(e.delta)
        } else if !s.menu.is_empty() {
            let len = if s.menu == "vault" {
                self.form.vault.len()
            } else {
                0
            };
            s.menu_skip = (s.menu_skip as isize - 3 * d.signum() as isize)
                .clamp(0, len.saturating_sub(7) as isize) as usize
        } else if s.panel == "pack" && s.hit(pt).id.starts_with("source") {
            self.form.offset = (self.form.offset as isize - d.signum() as isize)
                .clamp(0, self.form.sources.len().saturating_sub(3) as isize)
                as usize
        } else if s.panel == "preview" && self.preview.pic.is_some() {
            self.zoom(d.signum())
        } else if !s.panel.is_empty() || self.browser.path.is_empty() {
            s.scroll = (s.scroll - d).clamp(0., s.limit)
        } else if e.modifiers.control && self.grid() {
            self.change_tile(12. * d.signum())
        } else {
            self.browser.place.scroll =
                (self.browser.place.scroll - d).clamp(0., self.ui.layout.limit)
        }
        cx.notify()
    }
    fn adjust(&mut self, h: &Hit, p: [f32; 2]) {
        let [x, y, width, height] = h.rect;
        let t = ((p[0] - x) / width).clamp(0., 1.);
        if let Some(k) = h.id.strip_prefix("sl:") {
            let (min, max) = match k {
                "hue" => (0., 360.),
                "wash" => (10., 95.),
                "tileSize" => (72., 264.),
                _ => (0., 100.),
            };
            self.prefs[k] = json!((min + t * (max - min)).round() as i32);
            if k != "tileSize" {
                look::look(self.hwnd, &self.prefs, self.ui.max)
            }
        } else if h.id == "fontScroll" {
            let max = self.fonts.matches.len().saturating_sub(fonts::ROWS);
            self.fonts.seek((p[1] - y) / height * max as f32)
        } else if h.id == "scroll" || h.id == "panelScroll" {
            let pos = ((p[1] - y) / height).clamp(0., 1.);
            if h.id == "scroll" {
                self.browser.place.scroll = pos * self.ui.layout.limit
            } else {
                self.ui.scroll = pos * self.ui.limit
            }
        }
    }
    pub fn down(&mut self, e: &MouseDownEvent, w: &mut Window, cx: &mut Cx<Self>) {
        let p = [e.position.x.into(), e.position.y.into()];
        let h = self.ui.hit(p);
        let id = h.id.as_str();
        let m = e.modifiers;
        cx.notify();
        self.ui.drag = None;
        self.ui.box_rect = None;
        self.ui.point = p;
        self.ui.origin = p;
        if id == "fontScroll" {
            self.adjust(&h, p);
            self.ui.drag = Some(h);
            return;
        }
        if !self.ui.menu.is_empty() && id != "input:fontQuery" {
            self.close_menu();
            if let Some(op) = id.strip_prefix("choice:") {
                self.act(op, w, cx)
            }
            return;
        }
        if self.closing || self.pending["op"] == "drag" && self.ui.panel != "password" {
            return;
        }
        if let Some(k) = id.strip_prefix("input:") {
            if self.editor.field != k {
                self.edit(k);
                self.shape_editor(w)
            }
            if e.click_count >= 2 {
                self.editor.anchor = 0;
                self.editor.cursor = self.field(k).len()
            } else {
                self.editor.cursor = self.editor.index(p[0] - h.rect[0] - 10.);
                if !m.shift {
                    self.editor.anchor = self.editor.cursor
                }
                self.ui.drag = Some(h.clone())
            }
            w.notify_text_selection_changed(&self.focus);
            return;
        }
        self.edit("");
        if let Some(i) = id
            .strip_prefix("pickrow:")
            .and_then(|s| s.parse::<usize>().ok())
        {
            if let Err(e) = self.pick_row(i, m.control, m.shift, e.click_count >= 2) {
                self.note(format!("{e:#}"))
            }
            return;
        }
        if let Some(i) = id
            .strip_prefix("row:")
            .and_then(|s| s.parse::<usize>().ok())
        {
            if i >= self.browser.rows.len() {
                return;
            }
            if !self.browser.selected.contains(&i) || m.control || m.shift {
                self.browser.select(i, m.control, m.shift)
            } else {
                self.browser.current = Some(i)
            }
            if e.button == MouseButton::Right {
                self.menu("context", p[0], p[1]);
                return;
            }
            if e.click_count >= 2 && !m.control && !m.shift {
                self.open_row(i, false)
            } else if !m.control && !m.shift {
                self.ui.drag = Some(h)
            }
            return;
        }
        if e.button == MouseButton::Right {
            if id == "box" {
                self.menu("context", p[0], p[1])
            }
            return;
        }
        if let Some(menu) = id.strip_prefix("menu:") {
            self.menu(menu, h.rect[0], h.rect[1] + h.rect[3] + 6.);
            if menu == "font" {
                self.fonts.open(
                    || cx.text_system().all_font_names(),
                    get(&self.prefs, "font"),
                );
                self.edit("fontQuery");
            }
            return;
        }
        if id.starts_with("sl:") || matches!(id, "scroll" | "panelScroll") {
            self.adjust(&h, p);
            self.ui.drag = Some(h);
            return;
        }
        match id {
            "box" => {
                if !m.control && !m.shift {
                    self.browser.selected.clear();
                    self.browser.current = None
                }
                self.ui.initial = [p[0], p[1] + self.browser.place.scroll];
                self.ui.original = self.browser.selected.clone();
                self.ui.drag = Some(h)
            }
            "pan" => {
                self.ui.initial = self.preview.offset;
                self.ui.drag = Some(h)
            }
            "move" if e.click_count == 2 => self.act("max", w, cx),
            _ => self.act(id, w, cx),
        }
    }
    pub fn marquee(&mut self, auto: bool) {
        let s = &mut self.ui;
        let l = s.layout;
        let [x, y, width, height] = l.area;
        let [mx, my] = s.point;
        if auto {
            let speed = if my < y + 16. {
                -24.
            } else if my > y + height - 16. {
                24.
            } else {
                return;
            };
            self.browser.place.scroll = (self.browser.place.scroll + speed).clamp(0., l.limit)
        }
        let scroll = self.browser.place.scroll;
        let (ax, ay) = (s.initial[0], s.initial[1] - scroll);
        let (bx, by) = (mx.clamp(x, x + width), my.clamp(y, y + height));
        let (left, top, right, bottom) = (ax.min(bx), ay.min(by), ax.max(bx), ay.max(by));
        s.box_rect = Some([left, top, right - left, bottom - top]);
        let b = &mut self.browser;
        b.selected.clone_from(&s.original);
        let start = (((top + scroll - y) / l.step) as usize).saturating_sub(1) * l.cols;
        let end = (((bottom + scroll - y) / l.step) as usize + 1) * l.cols;
        for i in start..end.min(b.rows.len()) {
            let [rx, ry, rw, rh] = l.cell(i, scroll);
            if rx < right && rx + rw > left && ry < bottom && ry + rh > top {
                b.selected.insert(i);
            }
        }
        b.current = b.selected.last().copied();
        b.anchor = b.selected.first().copied()
    }
    fn drag_out(&mut self, cx: &mut Cx<Self>) {
        let b = &self.browser;
        let items = b.items();
        if items.is_empty() {
            return;
        }
        let req = json!({"op":"drag","path":b.path,"password":b.secret});
        if b.secret.is_empty()
            && b.all.iter().any(|f| {
                f.encrypted
                    && items.iter().any(|p| {
                        f.path == *p || f.path.strip_prefix(p).is_some_and(|s| s.starts_with('/'))
                    })
            })
        {
            self.prompt(req);
            return;
        }
        let (path, secret, hwnd, tx) = (
            PathBuf::from(&b.path),
            b.secret.clone(),
            self.hwnd,
            self.tx.clone(),
        );
        self.stop_thumb();
        self.pending = req;
        cx.defer(move |_| {
            let r = drag_out::start(hwnd, path, items, secret);
            let _ = tx.try_send(Msg::Drag(r));
        })
    }
    pub fn motion(&mut self, e: &MouseMoveEvent, _: &mut Window, cx: &mut Cx<Self>) {
        let p = [e.position.x.into(), e.position.y.into()];
        self.ui.point = p;
        let id = self.ui.hit(p).id;
        if id != self.ui.hover {
            self.ui.hover = id;
            self.ui.tips = Some(Instant::now());
            cx.notify()
        }
        let Some(h) = self.ui.drag.clone() else {
            return;
        };
        if e.pressed_button != Some(MouseButton::Left) {
            self.ui.drag = None;
            self.ui.box_rect = None;
            cx.notify();
            return;
        }
        let dx = p[0] - self.ui.origin[0];
        let dy = p[1] - self.ui.origin[1];
        match h.id.as_str() {
            "box" => self.marquee(false),
            "pan" => self.preview.offset = [self.ui.initial[0] + dx, self.ui.initial[1] + dy],
            id if id.starts_with("input:") => {
                self.editor.cursor = self.editor.index(p[0] - h.rect[0] - 10.)
            }
            id if id.starts_with("row:") => {
                if dx.abs() + dy.abs() > 6. {
                    self.ui.drag = None;
                    self.drag_out(cx)
                }
            }
            _ => self.adjust(&h, p),
        }
        cx.notify()
    }
    pub fn up(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Cx<Self>) {
        if let Some(h) = self.ui.drag.take() {
            if h.id.starts_with("sl:") {
                self.save()
            }
            if h.id.starts_with("row:")
                && let Some(i) = self.browser.current
            {
                self.browser.select(i, false, false)
            }
            self.ui.box_rect = None;
            self.ui.original.clear();
            cx.notify()
        }
    }
}
