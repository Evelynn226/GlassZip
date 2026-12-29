use super::*;
pub enum Output {
    List(String, Vec<archive::Entry>, u64),
    Child(tempfile::TempDir, PathBuf),
    Preview(Preview),
    Saved(PathBuf),
}
pub enum Msg {
    Done(Result<Output>, Option<String>),
    Progress(u8),
    Thumb(u64, String, Option<Pic>),
    Update(update::Status, bool),
    Tick,
    Exit,
    Begin(String, Vec<String>),
    Scanned(u64, Result<picker::Listing>),
    Drag(Result<bool>),
}
pub type Sender = async_channel::Sender<Msg>;
pub fn picture(img: image::DynamicImage) -> Result<Pic> {
    let (w, h) = (img.width(), img.height());
    let mut b = img.into_rgba8().into_raw();
    for pixel in b.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2)
    }
    let frame = ImageFrame::from_bgra(w, h, b, Duration::ZERO)?;
    Ok(Arc::new(RenderImage::from_frames([frame])))
}
pub fn needs_pass(e: &anyhow::Error) -> bool {
    e.is::<archive::PasswordRequired>()
        || [
            "需要密码",
            "密码格式无效",
            "无法读取文件，请检查密码",
            "无法解压，请检查密码",
            "读取失败，请检查密码",
        ]
        .iter()
        .any(|s| e.to_string().starts_with(s))
}
fn work(v: &Value, stop: &AtomicBool, tx: &Sender) -> Result<Output> {
    let high = std::sync::atomic::AtomicU8::new(0);
    let progress = |n: u8| {
        let n = n.min(99);
        if v["tree"] != true && high.fetch_max(n, Ordering::Relaxed) < n {
            let _ = tx.try_send(Msg::Progress(n));
        }
    };
    let job = archive::Job {
        stop,
        progress: &progress,
        password: get(v, "password"),
    };
    let path = Path::new(get(v, "path"));
    let item = get(v, "item");
    match get(v, "op") {
        "list" => {
            let entries = job.list(path)?;
            let p = archive::Job::first_volume(path);
            Ok(Output::List(
                p.to_string_lossy().into_owned(),
                entries,
                p.metadata()?.len(),
            ))
        }
        "nested" => {
            let (dir, p) = job.open_child(path, item)?;
            Ok(Output::Child(dir, p))
        }
        "preview" => {
            let mut preview = Preview {
                path: item.into(),
                zoom: 1.,
                ..Default::default()
            };
            if readable(item) {
                let (text, info) = job.text_preview(path, item)?;
                preview.text = text;
                preview.info = info.into()
            } else {
                let (img, w, h) = job.preview(path, item)?;
                preview.info = format!("{w} × {h}");
                preview.aspect = w as f32 / h.max(1) as f32;
                preview.pic = Some(picture(img)?)
            }
            Ok(Output::Preview(preview))
        }
        "pack" => Ok(Output::Saved(
            job.pack(&serde_json::from_value(v.clone())?)?,
        )),
        "extract" => {
            let items: Vec<String> = serde_json::from_value(v["items"].clone())?;
            let folder = v["folder"].as_str().map(Path::new);
            let delete = v["delete"] == true;
            let out = if v["tree"] == true {
                ensure!(!delete && items.is_empty(), "多级解压仅支持整包并保留原包");
                job.expand_tree(path, folder.context("请选择输出目录")?)?
            } else if v["command"] == true {
                ensure!(
                    items.is_empty() && folder.is_none(),
                    "命令仅支持就地整包解压"
                );
                job.smart_command(path, delete)?
            } else if delete || v["separate"] == true || v["smart"] == true {
                ensure!(
                    items.is_empty() && !(delete && (v["separate"] == true || folder.is_some())),
                    "此操作仅支持整包解压"
                );
                job.smart(path, folder, delete)?
            } else {
                job.extract(path, folder, &items)?
            };
            Ok(Output::Saved(out))
        }
        _ => bail!("无效的任务"),
    }
}
impl ZipApp {
    pub fn stop_thumb(&mut self) {
        self.generation += 1;
        if let Some(stop) = self.loading.take() {
            stop.store(true, Ordering::Relaxed)
        }
    }
    pub fn clear_images(&mut self, w: &mut Window, cx: &mut Cx<Self>) {
        self.stop_thumb();
        for pic in self.cache.drain().filter_map(|(_, p)| p) {
            cx.drop_image(pic, Some(w))
        }
        self.clear_preview(w, cx)
    }
    pub fn clear_preview(&mut self, w: &mut Window, cx: &mut Cx<Self>) {
        if let Some(pic) = self.preview.pic.take() {
            cx.drop_image(pic, Some(w))
        }
        self.preview = Preview::default()
    }
    pub fn load_thumb(&mut self, w: &mut Window, cx: &mut Cx<Self>) {
        if self.pending["op"] == "drag"
            || self.loading.is_some()
            || !self.ui.panel.is_empty()
            || !self.grid()
            || self.closing
        {
            return;
        }
        let range = self
            .ui
            .layout
            .visible(self.browser.rows.len(), self.browser.place.scroll);
        let rows = &self.browser.rows[range];
        let Some(row) = rows.iter().find(|r| {
            !r.dir
                && photo(&r.path)
                && !self.cache.contains_key(&r.path)
                && (!r.encrypted || !self.browser.secret.is_empty())
        }) else {
            return;
        };
        if self.cache.len() >= 100 {
            let old = self
                .cache
                .keys()
                .filter(|k| !rows.iter().any(|s| s.path == **k))
                .take(32)
                .cloned()
                .collect::<Vec<_>>();
            for k in old {
                if let Some(Some(pic)) = self.cache.remove(&k) {
                    cx.drop_image(pic, Some(w))
                }
            }
        }
        let item = row.path.clone();
        let path = self.browser.path.clone();
        let password = self.browser.secret.clone();
        let generation = self.generation;
        let stop = Arc::new(AtomicBool::new(false));
        self.loading = Some(stop.clone());
        let tx = self.tx.clone();
        thread::spawn(move || {
            let job = archive::Job {
                stop: &stop,
                progress: &|_| {},
                password: &password,
            };
            let pic = job
                .thumbnail(Path::new(&path), &item)
                .and_then(picture)
                .ok();
            let _ = tx.try_send(Msg::Thumb(generation, item, pic));
        });
    }
    pub fn submit(&mut self, v: Value) {
        if self.active.is_some() || self.closing {
            return;
        }
        self.stop_thumb();
        self.panel(if matches!(get(&v, "op"), "list" | "nested") {
            "opening"
        } else {
            "busy"
        });
        self.progress = 0;
        self.pending = v.clone();
        let stop = Arc::new(AtomicBool::new(false));
        self.active = Some(stop.clone());
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&v, &stop, &tx)))
                    .unwrap_or_else(|_| Err(anyhow::anyhow!("任务异常终止")));
            let mut warning = None;
            if result.is_ok() && v["remember"] == true && !get(&v, "password").is_empty() {
                let save = json!({"op":"vaultSave","label":v["saveLabel"],"key":v["saveKey"],"password":v["password"]});
                if let Err(e) = system::data().and_then(|dir| vault::request(&dir, &save)) {
                    warning = Some(format!("密码保存失败：{e:#}"))
                }
            }
            let _ = tx.try_send(Msg::Done(result, warning));
        });
    }
    pub fn check_update(&mut self, auto: bool) {
        if matches!(self.update, update::Status::Checking) {
            return;
        }
        self.update = update::Status::Checking;
        self.announce = false;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.try_send(Msg::Update(update::check(), auto));
        });
    }
    pub fn next_batch(&mut self, err: Option<String>) {
        let batch = &mut self.batch;
        if let Some(err) = err {
            batch
                .errors
                .push(format!("{}　{err}", base(&batch.paths[batch.index])))
        }
        batch.index += 1;
        if batch.index < batch.paths.len() {
            let v = json!({"op":"extract","path":batch.paths[batch.index],"folder":batch.folder,"items":[],"separate":true});
            self.submit(v)
        } else {
            let batch = std::mem::take(&mut self.batch);
            let total = batch.paths.len();
            if batch.errors.is_empty() {
                self.finish(batch.folder, format!("已分别解压 {total} 个压缩包"), false)
            } else {
                self.error(format!(
                    "已成功解压 {} / {total} 个压缩包\n{}",
                    total - batch.errors.len(),
                    batch.errors.join("\n")
                ))
            }
        }
    }
    fn finish(&mut self, path: String, label: String, packed: bool) {
        self.form = Form::default();
        self.exit_code = 0;
        if self.compact || self.prefs["autoClose"] == true {
            self.close()
        } else {
            self.result = (path, label, packed);
            self.panel("saved")
        }
    }
    pub fn done(
        &mut self,
        r: Result<Output>,
        warning: Option<String>,
        w: &mut Window,
        cx: &mut Cx<Self>,
    ) {
        self.active = None;
        if self.closing {
            let _ = self.tx.try_send(Msg::Exit);
            return;
        }
        let v = std::mem::take(&mut self.pending);
        let op = get(&v, "op");
        let pass = get(&v, "password").to_owned();
        if let Some(ref msg) = warning {
            self.note(msg)
        }
        match r {
            Err(e) if needs_pass(&e) && op != "pack" => {
                self.prompt(v);
            }
            Err(e) => {
                if v["child"] == true {
                    self.layers.truncate(self.parents.len())
                }
                let cancelled = e.to_string() == "操作已取消";
                if v["separate"] == true && !cancelled {
                    self.next_batch(Some(format!("{e:#}")));
                    return;
                }
                self.batch = Batch::default();
                self.after = if op == "pack" { "pack" } else { "" };
                if cancelled {
                    if self.quit_after && op != "pack" {
                        self.close()
                    } else {
                        self.panel(self.after)
                    }
                } else {
                    self.error(format!("{e:#}"))
                }
            }
            Ok(Output::List(path, all, bytes)) => {
                self.clear_images(w, cx);
                let key = if v["child"] == true {
                    self.parents.push(std::mem::take(&mut self.browser));
                    get(&v, "key").into()
                } else {
                    self.parents.clear();
                    self.layers.clear();
                    let time = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis() as u64;
                    self.history(json!({"path":path,"bytes":bytes,"time":time}));
                    path.clone()
                };
                self.browser = Browser {
                    path,
                    key,
                    all,
                    bytes,
                    secret: pass,
                    ..Default::default()
                };
                self.browser.rebuild();
                if self.prefs["defaultView"] != "last" {
                    self.prefs["gridView"] = json!(self.prefs["defaultView"] == "grid")
                }
                self.quit_after = false;
                self.panel("")
            }
            Ok(Output::Child(dir, path)) => {
                self.browser.secret = pass;
                self.layers.push(dir);
                self.submit(json!({"op":"list","path":path,"child":true,"key":format!("{}|{}",self.browser.key,get(&v,"item"))}))
            }
            Ok(Output::Preview(p)) => {
                self.clear_preview(w, cx);
                self.browser.secret = pass;
                self.preview = p;
                self.panel("preview")
            }
            Ok(Output::Saved(out)) => {
                if v["separate"] == true {
                    self.next_batch(warning);
                    return;
                }
                let label = if op == "pack" {
                    "压缩完成"
                } else if v["delete"] == true {
                    self.history(json!({"path":v["path"],"remove":true}));
                    self.home(w, cx);
                    "解压完成，已永久删除原包"
                } else {
                    if get(&v, "path") == self.browser.path {
                        self.browser.secret = pass
                    }
                    "解压完成"
                };
                self.exit_code = 0;
                if let Some(msg) = warning {
                    self.error(format!("{label}：{}\n{msg}", out.display()))
                } else {
                    self.finish(
                        out.to_string_lossy().into_owned(),
                        label.into(),
                        op == "pack",
                    )
                }
            }
        }
    }
}
