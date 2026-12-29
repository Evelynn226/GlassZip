use super::*;
impl Paint<'_> {
    fn switch(&mut self, [x, y, w, h]: Rect, id: &str, title: &str, on: bool) {
        self.label([x, y, w - 50., h], title);
        self.bg(
            [x + w - 40., y + h / 2. - 11., 40., 22.],
            if on {
                alpha(self.accent, 255)
            } else {
                self.rail
            },
            11.,
        );
        self.bg(
            [
                x + w - if on { 20. } else { 37. },
                y + h / 2. - 8.5,
                17.,
                17.,
            ],
            if on && self.dark {
                0x112b24ff
            } else {
                0xffffffff
            },
            9.,
        );
        self.zone([x, y, w, h], id, "")
    }
    fn select(&mut self, r: Rect, id: &str, label: &str) {
        let [x, y, w, h] = r;
        self.bg(
            r,
            if self.hot == id {
                self.rail
            } else if self.dark {
                0x090e1288
            } else {
                0xffffffcd
            },
            8.,
        );
        self.outline(r, self.rail, 8.);
        self.text(
            [x + 11., y, w - 42., h],
            label,
            self.fs - 1.,
            self.fg,
            -1,
            false,
        );
        self.glyph([x + w - 30., y, 24., h], "\u{e70d}", self.soft, 12.);
        self.zone(r, id, "")
    }
}
impl ZipApp {
    pub fn popup(&self, b: &mut Paint) {
        let kind = self.ui.menu.as_str();
        let mut list: Vec<(String, String)> = Vec::new();
        match kind {
            "smart" | "context" => {
                if kind == "context" {
                    if self.browser.current.is_some() {
                        list.push(("openRow".into(), "打开或预览".into()))
                    }
                    list.push((
                        "smart".into(),
                        if self.browser.selected.is_empty() {
                            "智能解压"
                        } else {
                            "解压所选"
                        }
                        .into(),
                    ));
                    list.push(("dest".into(), "解压到…".into()));
                    list.push(("all".into(), "全选".into()))
                }
                if self.browser.selected.is_empty() {
                    list.push(("tree".into(), "多级解压到…".into()));
                    if self.parents.is_empty() {
                        list.push(("delete".into(), "智能解压并删除原包".into()))
                    }
                }
            }
            "theme" => list.extend([
                ("theme:system".into(), "跟随系统".into()),
                ("theme:light".into(), "浅色".into()),
                ("theme:dark".into(), "深色".into()),
            ]),
            "defaultView" => list.extend([
                ("defaultView:last".into(), "记住上次".into()),
                ("defaultView:list".into(), "列表视图".into()),
                ("defaultView:grid".into(), "网格视图".into()),
            ]),
            "font" => return self.font_popup(b),
            "vault" => list.extend(
                self.form
                    .vault
                    .iter()
                    .skip(self.ui.menu_skip)
                    .take(7)
                    .map(|v| (format!("fill:{}", v["id"]), get(v, "label").to_owned())),
            ),
            "size" => list.extend((12..=20).map(|i| (format!("size:{i}"), format!("{i} px")))),
            _ => {}
        }
        if list.is_empty() {
            list.push(("".into(), "暂无可选项".into()))
        }
        let w = if matches!(kind, "theme" | "defaultView") {
            198.
        } else if kind == "size" {
            126.
        } else {
            230.
        };
        let h = list.len() as f32 * 34. + 14.;
        let [ax, ay] = self.ui.menu_at;
        let x = ax.min(self.ui.w - w - 10.).max(8.);
        let y = if matches!(kind, "size" | "theme" | "defaultView")
            && ay + h > self.ui.h - 8.
            && ay > h + 54.
        {
            ay - h - 49.
        } else {
            ay.min(self.ui.h - h - 8.).max(6.)
        };
        b.zone([0., 0., self.ui.w, self.ui.h], "block", "");
        b.card([x, y, w, h], 255, 12.);
        for (i, (key, t)) in list.iter().enumerate() {
            let id = format!("choice:{key}");
            let r = [x + 6., y + 7. + i as f32 * 34., w - 12., 34.];
            let selected = match kind {
                "size" => key == &format!("size:{}", self.prefs["size"]),
                "theme" | "defaultView" => key == &format!("{kind}:{}", get(&self.prefs, kind)),
                _ => false,
            };
            if selected || b.hot == id {
                b.bg(r, if selected { b.active } else { b.hover }, 7.)
            }
            if selected {
                b.glyph(
                    [r[0] + r[2] - 29., r[1], 22., r[3]],
                    "\u{e73e}",
                    b.accent,
                    13.,
                )
            }
            b.text(
                [
                    r[0] + 8.,
                    r[1],
                    r[2] - if selected { 38. } else { 16. },
                    34.,
                ],
                t,
                b.fs.min(16.),
                if key == "delete" {
                    if b.dark { 0xff978a } else { 0xb3221a }
                } else {
                    b.fg
                },
                -1,
                false,
            );
            b.zone(
                r,
                &id,
                if key == "delete" {
                    "永久删除，不经过回收站"
                } else {
                    ""
                },
            )
        }
        let total = match kind {
            "vault" => self.form.vault.len(),
            _ => 0,
        };
        if total > 7 {
            b.bg(
                [
                    x + w - 6.,
                    y + 8. + (h - 36.) * self.ui.menu_skip as f32 / (total - 7) as f32,
                    3.,
                    20.,
                ],
                alpha(b.soft, 200),
                2.,
            )
        }
    }
    pub fn overlay(&self, b: &mut Paint) -> f32 {
        let s = &self.ui;
        let (w, h) = (s.w, s.h);
        let panel = s.panel;
        if panel == "opening" {
            b.zone([0., 58., w, h - 58.], "block", "");
            b.zone([0., 0., w - 140., 58.], "move", "");
            b.zone([36., h - 44., 215., 42.], "cancel", "取消读取  Esc");
            return 0.;
        }
        if !self.compact {
            b.bg(
                [0., 0., w, h],
                if b.dark { 0x02070b65 } else { 0x39537b38 },
                0.,
            );
            b.zone(
                [0., 0., w, h],
                if panel == "busy" { "block" } else { "cancel" },
                "",
            )
        }
        if panel == "picker" {
            return self.picker_panel(b);
        }
        if panel == "preview" {
            return self.preview_panel(b);
        }
        let settings = matches!(panel, "settings" | "versions" | "vault");
        let (width, height) = match panel {
            "settings" | "versions" | "vault" => (492., h - 40.),
            "pack" => (
                590.,
                (h - 20.).min(if self.form.encrypt { 686. } else { 542. }),
            ),
            "busy" => (440., 200.),
            "password" => (440., 342.),
            "multi" => (460., 230.),
            "error" => (475., 306.),
            _ => (478., 250.),
        };
        let (x, y, ww, hh) = if self.compact {
            (0., 0., w, h)
        } else {
            (
                if settings {
                    w - width - 23.
                } else {
                    (w - width) * 0.5
                },
                (h - height) * 0.5,
                width,
                height,
            )
        };
        let card = [x, y, ww, hh];
        if !self.compact {
            b.card(card, if panel == "busy" { 230 } else { 251 }, 18.)
        }
        b.zone(card, "block", "");
        b.zone([x, y, ww, 54.], "move", "");
        if settings {
            for (i, (id, t, glyph)) in [
                ("settings", "外观设置", "\u{e790}"),
                ("vault", "密码管理器", "\u{e72e}"),
                ("versions", "软件更新", "\u{e895}"),
            ]
            .iter()
            .enumerate()
            {
                let left = x + 18. + i as f32 * 132.;
                let r = [left, y + 11., 127., 35.];
                let on = panel == *id;
                if on || b.hot == *id {
                    b.bg(r, if on { b.active } else { b.hover }, 10.)
                }
                let color = if on { b.accent } else { b.soft };
                b.glyph([left + 9., r[1], 24., 35.], glyph, color, 15.);
                b.text(
                    [left + 35., r[1], 90., 35.],
                    *t,
                    (b.fs - 1.).clamp(13., 16.),
                    color,
                    -1,
                    on,
                );
                b.zone(r, id, "")
            }
            b.tool(
                [x + ww - 51., y + 11., 34., 34.],
                "cancel",
                "\u{e711}",
                "关闭",
                false,
            );
            b.bg([x + 1., y + 56., ww - 2., 1.], b.rail, 0.);
            let area = [x + 4., y + 57., ww - 8., hh - 118.];
            let mut content = 0.;
            b.region(area, |b| {
                let at = [x + 24., y + 69. - s.scroll, ww - 48., area[3]];
                content = match panel {
                    "vault" => self.vault_panel(b, at),
                    "versions" => self.update_panel(b, at),
                    _ => self.appearance(b, at),
                }
            });
            let limit = (content + 24. - area[3]).max(0.);
            b.scroll(area, s.scroll, limit, "panelScroll");
            b.bg([x + 1., y + hh - 61., ww - 2., 1.], b.rail, 0.);
            if panel == "settings" {
                let reset = [x + 14., y + hh - 48., 134., 36.];
                if b.hot == "reset" {
                    b.bg(reset, b.hover, 9.)
                }
                b.text(reset, "恢复默认偏好", b.fs.min(16.) - 1., b.soft, 0, false);
                b.zone(reset, "reset", "")
            }
            b.primary([x + ww - 110., y + hh - 49., 86., 37.], "cancel", "完成");
            return limit;
        }
        if panel == "pack" {
            return self.pack_panel(b, card);
        }
        let left = x + 24.;
        let full = ww - 48.;
        let v = &self.pending;
        let op = get(v, "op");
        let title = match panel {
            "busy" if v["separate"] == true => format!(
                "分别解压  ·  {} / {}",
                self.batch.index + 1,
                self.batch.paths.len()
            ),
            "busy" if v["delete"] == true => "智能解压并删除".into(),
            "busy" if v["tree"] == true => "多级解压".into(),
            "busy" if v["smart"] == true => "智能解压".into(),
            "busy" => match op {
                "preview" => "读取预览",
                "pack" => "正在压缩",
                _ => "正在解压",
            }
            .into(),
            "password" => if v["delete"] == true {
                "输入密码 · 成功后永久删除原包"
            } else {
                "输入压缩包密码"
            }
            .into(),
            "multi" => format!("已选择 {} 个压缩包", self.batch.paths.len()),
            "error" => "操作未完成".into(),
            _ => self.result.1.clone(),
        };
        b.icon([left, y + 24., 28., 28.], "brand");
        b.text(
            [left + 40., y + 15., full - 41., 46.],
            title,
            18.,
            b.fg,
            -1,
            true,
        );
        match panel {
            "busy" => {
                let path = match op {
                    "pack" => "output",
                    "nested" | "preview" => "item",
                    _ => "path",
                };
                b.label([left, y + 65., full, 32.], base(get(v, path)));
                let bar = [left, y + 111., full, 9.];
                b.bg(bar, b.rail, 5.);
                if self.progress > 0 {
                    b.bg(
                        [left, y + 111., full * self.progress as f32 / 100., 9.],
                        alpha(b.accent, 255),
                        5.,
                    )
                } else {
                    let t = self.ui.time.map_or(0., |t| t.elapsed().as_secs_f32());
                    let phase = (t * std::f32::consts::PI).sin() * 0.5 + 0.5;
                    b.bg(
                        [left + phase * full * 0.76, y + 111., full * 0.24, 9.],
                        alpha(b.accent, 255),
                        5.,
                    )
                }
                let status = if self
                    .active
                    .as_ref()
                    .is_some_and(|s| s.load(Ordering::Relaxed))
                {
                    "正在取消…".into()
                } else if self.progress == 0 {
                    "处理中…".into()
                } else if self.progress == 99 && op == "extract" {
                    "正在校验…".into()
                } else {
                    format!("{}%", self.progress)
                };
                b.text(
                    [left, y + 135., full - 100., 40.],
                    status,
                    b.fs,
                    b.fg,
                    -1,
                    true,
                );
                b.btn(
                    [left + full - 80., y + 137., 80., 34.],
                    "cancel",
                    "取消",
                    false,
                )
            }
            "password" => {
                b.small(
                    [left, y + 61., full, 29.],
                    format!(
                        "{}{}",
                        if !get(v, "password").is_empty() {
                            "密码不正确，请重试  ·  "
                        } else {
                            ""
                        },
                        base(get(v, "path"))
                    ),
                );
                b.input(self, [left, y + 98., full - 45., 40.], "pass", "密码");
                b.tool(
                    [left + full - 39., y + 99., 39., 38.],
                    "revealPass",
                    "\u{e7b3}",
                    "显示或隐藏密码",
                    self.form.reveal,
                );
                b.select(
                    [left, y + 153., full, 36.],
                    "menu:vault",
                    "选择已保存的密码",
                );
                if op != "drag" {
                    b.switch(
                        [left, y + 200., full, 36.],
                        "remember",
                        "成功后记住密码",
                        self.form.remember,
                    )
                } else {
                    b.small([left, y + 200., full, 36.], "填入密码后，请重新拖动文件。")
                }
                b.btn(
                    [left + full - 184., y + hh - 64., 82., 39.],
                    "cancel",
                    "取消",
                    false,
                );
                b.primary([left + full - 92., y + hh - 64., 92., 39.], "retry", "确定")
            }
            "multi" => {
                b.small(
                    [left, y + 72., full, 36.],
                    "分别展开到同一位置，或一起打包为新压缩包。",
                );
                b.btn([left, y + hh - 68., 74., 40.], "cancel", "取消", false);
                b.btn(
                    [left + 92., y + hh - 68., 144., 40.],
                    "many",
                    "添加到压缩包",
                    false,
                );
                b.primary(
                    [left + full - 150., y + hh - 68., 150., 40.],
                    "batch",
                    "分别解压到…",
                )
            }
            "error" | "saved" => {
                let text = if panel == "saved" {
                    &self.result.0
                } else {
                    &self.problem
                };
                let area = [left, y + 68., full, hh - 150.];
                let mut doc = Preview {
                    text: text.clone(),
                    ..Default::default()
                };
                doc.wrap((full / (b.fs * 0.69)) as usize);
                let limit = self.lines(b, area, &doc.lines);
                if panel == "saved" {
                    b.btn(
                        [left, y + hh - 61., 113., 38.],
                        "reveal",
                        "打开文件夹",
                        false,
                    );
                    if self.result.2 {
                        b.btn(
                            [left + 125., y + hh - 61., 128., 38.],
                            "viewSaved",
                            "浏览压缩包",
                            false,
                        )
                    }
                }
                b.primary(
                    [left + full - 85., y + hh - 61., 85., 38.],
                    "cancel",
                    "确定",
                );
                return limit;
            }
            _ => {}
        }
        0.
    }
    fn lines(&self, b: &mut Paint, area: Rect, lines: &[String]) -> f32 {
        let d = b.fs + 11.;
        let limit = (lines.len() as f32 * d - area[3]).max(0.);
        let start = (self.ui.scroll / d) as usize;
        b.region(area, |b| {
            for (i, text) in lines
                .iter()
                .enumerate()
                .skip(start)
                .take((area[3] / d) as usize + 2)
            {
                b.text(
                    [
                        area[0] + 1.,
                        area[1] + i as f32 * d - self.ui.scroll,
                        area[2] - 11.,
                        d,
                    ],
                    text,
                    b.fs,
                    b.fg,
                    -1,
                    false,
                )
            }
        });
        b.scroll(area, self.ui.scroll, limit, "panelScroll");
        limit
    }
    fn preview_panel(&self, b: &mut Paint) -> f32 {
        let p = &self.preview;
        let w = self.ui.w;
        let h = self.ui.h;
        let area = [42., 84., w - 84., h - 163.];
        b.card([18., 18., w - 36., h - 36.], 253, 16.);
        b.zone([18., 18., w - 36., h - 36.], "block", "");
        b.zone([18., 18., w - 36., 58.], "move", "");
        b.text(
            [42., 28., w - 132., 43.],
            base(&p.path),
            17.,
            b.fg,
            -1,
            true,
        );
        b.tool(
            [w - 70., 29., 38., 38.],
            "cancel",
            "\u{e711}",
            "关闭预览",
            false,
        );
        b.small([42., h - 67., 202., 36.], &p.info);
        b.tool(
            [w - 131., h - 69., 41., 38.],
            "prev",
            "\u{e76b}",
            "上一个",
            false,
        );
        b.tool(
            [w - 78., h - 69., 41., 38.],
            "next",
            "\u{e76c}",
            "下一个",
            false,
        );
        if let Some(pic) = &p.pic {
            let ww = area[2].min(area[3] * p.aspect) * p.zoom;
            let hh = ww / p.aspect;
            b.region(area, |b| {
                b.pic(
                    [
                        (w - ww) * 0.5 + p.offset[0],
                        area[1] + (area[3] - hh) * 0.5 + p.offset[1],
                        ww,
                        hh,
                    ],
                    pic,
                    4.,
                    false,
                )
            });
            b.zone(area, "pan", "");
            b.tool(
                [w / 2. - 100., h - 68., 36., 36.],
                "zoom:-1",
                "\u{e738}",
                "缩小",
                false,
            );
            b.btn(
                [w / 2. - 56., h - 68., 112., 36.],
                "zoom:0",
                format!("适应  {:.0}%", p.zoom * 100.),
                false,
            );
            b.tool(
                [w / 2. + 64., h - 68., 36., 36.],
                "zoom:1",
                "\u{e710}",
                "放大",
                false,
            );
            0.
        } else {
            b.btn(
                [w / 2. - 57., h - 68., 114., 36.],
                "copyText",
                "复制全文",
                false,
            );
            self.lines(b, area, &p.lines)
        }
    }

    fn appearance(&self, b: &mut Paint, [x, y, w, _]: Rect) -> f32 {
        let p = &self.prefs;
        b.label([x, y, 120., 36.], "外观模式");
        b.select(
            [x + w - 198., y, 198., 36.],
            "menu:theme",
            match get(p, "theme") {
                "light" => "浅色",
                "dark" => "深色",
                _ => "跟随系统",
            },
        );
        b.switch(
            [x, y + 44., w, 36.],
            "toggle:glass",
            "玻璃效果",
            p["glass"] == true,
        );
        for (i, (k, t, max)) in [
            ("frost", "磨砂度", 100.),
            ("refraction", "折射度", 100.),
            ("saturation", "饱和度", 100.),
            ("tint", "染色强度", 100.),
            ("hue", "色调", 360.),
            ("wash", "底色浓度", 95.),
        ]
        .iter()
        .enumerate()
        {
            let yy = y + 80. + i as f32 * 28.;
            let min = if *k == "wash" { 10. } else { 0. };
            b.text(
                [x, yy, 98., 28.],
                *t,
                (b.fs - 1.).clamp(12., 16.),
                b.fg,
                -1,
                false,
            );
            let n = number(p, k);
            b.slider(
                [x + 94., yy, w - 152., 28.],
                &format!("sl:{k}"),
                (n - min) / (max - min),
            );
            b.text(
                [x + w - 62., yy, 62., 28.],
                format!("{n:.0}{}", if *k == "hue" { "°" } else { "%" }),
                b.fs - 1.,
                b.soft,
                1,
                false,
            )
        }
        b.small(
            [x, y + 249., w, 28.],
            if p["glass"] == false {
                "已关闭玻璃效果，使用纯色背景。"
            } else if matches!(rf_glass::state(self.hwnd), rf_glass::GlassState::Starting) {
                "正在准备玻璃背景…"
            } else if self.ui.live {
                "实时折射窗口背后的桌面，仅在本机处理。"
            } else {
                "玻璃效果暂不可用，正在使用纯色背景。"
            },
        );
        b.bg([x, y + 286., w, 1.], b.rail, 0.);
        let size = x + w - 126.;
        b.label([x, y + 295., 150., 29.], "字体");
        b.label([size, y + 295., 120., 29.], "字号");
        b.select([x, y + 328., w - 140., 37.], "menu:font", get(p, "font"));
        b.select(
            [size, y + 328., 126., 37.],
            "menu:size",
            &format!("{} px", p["size"]),
        );
        b.label([x, y + 382., 126., 36.], "默认视图");
        b.select(
            [x + w - 198., y + 382., 198., 36.],
            "menu:defaultView",
            match get(p, "defaultView") {
                "list" => "列表视图",
                "grid" => "网格视图",
                _ => "记住上次",
            },
        );
        b.switch(
            [x, y + 429., w, 36.],
            "toggle:showRecent",
            "显示并记录最近打开的压缩包",
            p["showRecent"] == true,
        );
        b.switch(
            [x, y + 468., w, 36.],
            "toggle:spacePreview",
            "空格键预览图片和文本",
            p["spacePreview"] == true,
        );
        b.switch(
            [x, y + 507., w, 36.],
            "toggle:autoClose",
            "压缩或解压成功后自动关闭窗口",
            p["autoClose"] == true,
        );
        b.bg([x, y + 556., w, 1.], b.rail, 0.);
        b.text([x, y + 567., w, 32.], "系统集成", b.fs, b.fg, -1, true);
        b.switch(
            [x, y + 602., w, 36.],
            "shell",
            "资源管理器右键菜单和打开方式",
            self.registered,
        );
        b.small(
            [x, y + 639., w, 30.],
            "新版右键菜单可通过安装目录中的 Install-Menu.cmd 注册。",
        );
        b.label([x, y + 678., w - 164., 37.], "双击打开压缩包");
        b.btn(
            [x + w - 150., y + 678., 150., 37.],
            "defaults",
            "设置默认应用",
            false,
        );
        720.
    }
    fn vault_panel(&self, b: &mut Paint, [x, y, w, height]: Rect) -> f32 {
        let f = &self.form;
        b.switch(
            [x, y, w, 41.],
            "toggle:autoFill",
            "匹配压缩包时自动填入密码",
            self.prefs["autoFill"] == true,
        );
        b.small(
            [x, y + 46., w, 29.],
            "密码由当前 Windows 账户加密保存在本机。",
        );
        b.input(self, [x, y + 88., w, 38.], "label", "密码名称");
        b.input(self, [x, y + 137., w - 48., 38.], "pass", "密码");
        b.tool(
            [x + w - 42., y + 138., 42., 36.],
            "revealPass",
            "\u{e7b3}",
            "显示或隐藏密码",
            f.reveal,
        );
        b.primary(
            [x + w - 126., y + 189., 126., 39.],
            "vaultSave",
            if f.edit > 0 {
                "保存修改"
            } else {
                "添加密码"
            },
        );
        if f.edit > 0 {
            b.btn([x, y + 189., 92., 39.], "clearEdit", "取消编辑", false)
        }
        b.text(
            [x, y + 244., w, 38.],
            format!("已保存的密码  ·  {}", f.vault.len()),
            b.fs,
            b.fg,
            -1,
            true,
        );
        for (i, v) in f
            .vault
            .iter()
            .enumerate()
            .skip(((self.ui.scroll - 290.) / 46.) as usize)
            .take((height / 46.) as usize + 2)
        {
            let yy = y + 289. + i as f32 * 46.;
            b.label([x, yy, w - 155., 36.], get(v, "label"));
            b.btn(
                [x + w - 150., yy, 70., 36.],
                &format!("vaultEdit:{}", v["id"]),
                "编辑",
                false,
            );
            b.btn(
                [x + w - 73., yy, 73., 36.],
                &format!("vaultDelete:{}", v["id"]),
                if f.delete_confirm.is_some_and(|(id, _)| v["id"] == id) {
                    "确认删除"
                } else {
                    "删除"
                },
                false,
            )
        }
        290. + f.vault.len() as f32 * 46.
    }
    fn update_panel(&self, b: &mut Paint, [x, y, w, _]: Rect) -> f32 {
        use update::Status::*;
        b.icon([x, y + 13., 54., 54.], "brand");
        b.text(
            [x + 70., y + 8., w - 80., 34.],
            "GlassZip",
            21.,
            b.fg,
            -1,
            true,
        );
        b.small(
            [x + 70., y + 40., w - 80., 26.],
            concat!("当前版本   v", env!("CARGO_PKG_VERSION")),
        );
        b.bg([x, y + 88., w, 1.], b.rail, 0.);
        b.switch(
            [x, y + 102., w, 39.],
            "toggle:autoUpdateCheck",
            "自动检查软件更新",
            self.prefs["autoUpdateCheck"] == true,
        );
        b.small(
            [x, y + 142., w, 26.],
            "启动时自动检查，每 24 小时一次。发现新版本时提醒你。",
        );
        let available = matches!(&self.update, Available(_));
        let checking = matches!(&self.update, Checking);
        let status = match &self.update {
            Idle => "检查 GitHub 上发布的最新版本".into(),
            Checking => "正在连接 GitHub…".into(),
            Current => "已是最新版本".into(),
            Available(tag) => format!("发现新版本  v{tag}"),
            Failed(e) => e.clone(),
        };
        b.bg(
            [x, y + 192., w, 108.],
            if available { b.active } else { b.hover },
            13.,
        );
        b.text(
            [x + 16., y + 198., w - 32., 42.],
            status,
            b.fs.min(16.),
            if available { b.accent } else { b.fg },
            -1,
            true,
        );
        b.primary(
            [x + 16., y + 246., 134., 37.],
            if checking {
                "block"
            } else if available {
                "release"
            } else {
                "check"
            },
            if checking {
                "检查中…"
            } else if available {
                "前往发布页"
            } else {
                "检查更新"
            },
        );
        b.btn(
            [x + 161., y + 246., 120., 37.],
            if available { "check" } else { "release" },
            if available {
                "重新检查"
            } else {
                "查看发布页"
            },
            false,
        );
        let link = [x, y + 326., w, 42.];
        if b.hot == "project" {
            b.bg(link, b.hover, 8.)
        }
        b.label([x, y + 326., 98., 42.], "项目主页");
        b.text(
            [x + 100., y + 326., w - 130., 42.],
            "github.com/Evelynn226/GlassZip",
            b.fs.min(15.),
            b.accent,
            1,
            false,
        );
        b.glyph([x + w - 24., y + 326., 24., 42.], "\u{e8a7}", b.accent, 14.);
        b.zone(link, "project", update::HOME);
        375.
    }
    fn pack_panel(&self, b: &mut Paint, [x, y, w, h]: Rect) -> f32 {
        let f = &self.form;
        let left = x + 24.;
        let ww = w - 48.;
        b.text(
            [left, y + 10., w - 100., 45.],
            "添加到压缩包",
            19.,
            b.fg,
            -1,
            true,
        );
        b.tool(
            [x + w - 54., y + 11., 37., 37.],
            "cancel",
            "\u{e711}",
            "关闭",
            false,
        );
        let area = [x + 5., y + 61., w - 10., h - 131.];
        let a = y + 65. - self.ui.scroll;
        b.region(area, |b| {
            b.label(
                [left, a, 240., 36.],
                format!("待压缩项目  ·  {}", f.sources.len()),
            );
            b.btn([left + ww - 225., a, 100., 35.], "files", "添加文件", false);
            b.btn([left + ww - 116., a, 116., 35.], "dir", "添加文件夹", false);
            let list = [left, a + 45., ww, 108.];
            b.bg(list, b.hover, 10.);
            b.zone(list, "source", "");
            if f.sources.is_empty() {
                b.text(list, "选择或拖入文件和文件夹", b.fs, b.soft, 0, false)
            }
            for (i, path) in f.sources.iter().enumerate().skip(f.offset).take(3) {
                let yy = a + 47. + (i - f.offset) as f32 * 35.;
                b.small([left + 12., yy, ww - 64., 33.], path);
                b.tool(
                    [left + ww - 41., yy, 32., 32.],
                    &format!("remove:{i}"),
                    "\u{e711}",
                    "移除",
                    false,
                )
            }
            if f.sources.len() > 3 {
                b.bg(
                    [
                        left + ww - 5.,
                        a + 49. + 75. * f.offset as f32 / (f.sources.len() - 3) as f32,
                        3.,
                        24.,
                    ],
                    alpha(b.soft, 170),
                    2.,
                )
            }
            b.input(self, [left, a + 168., ww - 88., 39.], "output", "保存路径");
            b.btn(
                [left + ww - 80., a + 168., 80., 39.],
                "output",
                "浏览…",
                false,
            );
            b.label([left, a + 224., 73., 35.], "格式");
            for (i, (fmt, tag)) in [("7z", "7Z"), ("zip", "ZIP")].iter().enumerate() {
                b.btn(
                    [left + 71. + i as f32 * 71., a + 224., 64., 35.],
                    &format!("format:{fmt}"),
                    *tag,
                    f.format == *fmt,
                )
            }
            b.label([left + 240., a + 224., 76., 35.], "算法");
            let methods = if f.format == "zip" {
                ["Deflate", "ZSTD"]
            } else {
                ["ZSTD", "LZMA2"]
            };
            for (i, m) in methods.iter().enumerate() {
                b.btn(
                    [left + 310. + i as f32 * 120., a + 224., 112., 35.],
                    &format!("method:{m}"),
                    *m,
                    f.method == *m,
                )
            }
            b.small(
                [left, a + 268., ww, 27.],
                match f.method.as_str() {
                    "ZSTD" => "ZSTD 速度快，接收方需要支持该算法的解压工具。",
                    "Deflate" => "Deflate 兼容性好，适合跨平台分享。",
                    _ => "LZMA2 适合优先考虑压缩率的场景。",
                },
            );
            b.label([left, a + 306., 90., 36.], "压缩等级");
            for (i, t) in ["最快", "快速", "标准", "最大", "极限"].iter().enumerate() {
                let level = 1 + i * 2;
                b.btn(
                    [left + 98. + 90. * i as f32, a + 306., 82., 36.],
                    &format!("level:{level}"),
                    *t,
                    f.level as usize == level,
                )
            }
            b.switch(
                [left, a + 357., ww, 37.],
                "encrypt",
                "使用密码加密",
                f.encrypt,
            );
            if f.encrypt {
                b.input(
                    self,
                    [left, a + 405., ww / 2. - 6., 38.],
                    "pass",
                    "输入密码",
                );
                b.input(
                    self,
                    [left + ww / 2. + 6., a + 405., ww / 2. - 6., 38.],
                    "confirm",
                    "再次输入密码",
                );
                b.select(
                    [left, a + 456., ww / 2. - 6., 37.],
                    "menu:vault",
                    "选择已保存的密码",
                );
                b.switch(
                    [left + ww / 2. + 17., a + 456., ww / 2. - 17., 37.],
                    "remember",
                    "记住密码",
                    f.remember,
                );
                if f.format == "7z" {
                    b.switch([left, a + 502., ww, 36.], "hide", "加密文件名", f.hide)
                }
            }
        });
        let end = if !f.encrypt {
            401.
        } else if f.format == "7z" {
            548.
        } else {
            501.
        };
        let limit = (end - area[3]).max(0.);
        b.scroll(area, self.ui.scroll, limit, "panelScroll");
        b.bg([x + 1., y + h - 67., w - 2., 1.], b.rail, 0.);
        b.btn(
            [left + ww - 230., y + h - 54., 94., 39.],
            "cancel",
            "取消",
            false,
        );
        b.primary(
            [left + ww - 121., y + h - 54., 121., 39.],
            "compress",
            "开始压缩",
        );
        limit
    }
}
