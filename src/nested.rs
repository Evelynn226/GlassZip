//! Unpack one selected archive on demand, or expand an entire tree on explicit request.
use super::*;

fn supported(path: &Path) -> bool {
    path.extension()
        .is_some_and(|s| EXT.iter().any(|e| s.eq_ignore_ascii_case(e)))
        || Source::new(path).split()
}

impl Job<'_> {
    pub fn open_child(&self, file: &Path, item: &str) -> Result<(tempfile::TempDir, PathBuf)> {
        validate_name(item)?;
        ensure!(supported(Path::new(item)), "不支持的内层压缩格式");
        let entries = self.list(file)?;
        let src = Source::new(Path::new(item));
        let mut names = vec![];
        let mut size = 0u64;
        for entry in entries.into_iter().filter(|e| !e.dir) {
            let selected = if src.split() {
                let candidate = Source::new(Path::new(&entry.path));
                candidate.split() && src.member(candidate.index)? == Path::new(&entry.path)
            } else {
                entry.path == item
            };
            if selected {
                size = size.saturating_add(entry.size);
                names.push(entry.path);
            }
        }
        ensure!(names.iter().any(|name| name == item), "找不到内层压缩包");
        ensure!(
            size <= 8 * 1024 * 1024 * 1024,
            "内层压缩包超过 8 GiB，请先解压到磁盘"
        );
        let temp = tempfile::Builder::new()
            .prefix("GlassZip-nested-")
            .tempdir()?;
        let paths = self.export(file, temp.path(), &names)?;
        let path = paths
            .into_iter()
            .find(|p| p.file_name() == Path::new(item).file_name())
            .context("内层压缩包未解出")?;
        ensure!(path.is_file(), "内层压缩包无效");
        Ok((temp, path))
    }

    pub fn expand_tree(&self, file: &Path, dest: &Path) -> Result<PathBuf> {
        ensure!(dest.is_dir(), "请选择目标文件夹");
        let staging = tempfile::Builder::new()
            .prefix(".glasszip-tree-")
            .tempdir_in(dest)?;
        let source = Source::new(file);
        validate_name(&source.stem)?;
        let mut pending = vec![(file.to_owned(), staging.path().to_owned(), 1)];
        let mut count = 0;
        let mut bytes = 0u64;
        let mut files = 0;
        while let Some((path, dir, depth)) = pending.pop() {
            count += 1;
            ensure!(
                depth <= 8 && count <= 128,
                "多级解压最多支持 8 层、128 个压缩包，请分批处理"
            );
            let explain = |e: anyhow::Error| {
                if depth > 1 && !self.password.is_empty() && e.is::<PasswordRequired>() {
                    anyhow::anyhow!(
                        "内层压缩包「{}」密码不匹配，请双击逐层打开并分别输入密码",
                        path.file_name().unwrap_or_default().to_string_lossy()
                    )
                } else {
                    e
                }
            };
            let entries = self.list(&path).map_err(explain)?;
            files += entries.len();
            for e in &entries {
                bytes = bytes.saturating_add(e.size);
            }
            ensure!(
                bytes <= 16 * 1024 * 1024 * 1024 && files <= 100000,
                "多级解压超过 16 GiB 或 10 万个项目，请分批处理"
            );
            self.extract(&path, Some(&dir), &[]).map_err(explain)?;
            let mut children = Vec::new();
            let mut folders = vec![dir];
            while let Some(parent) = folders.pop() {
                for child in fs::read_dir(parent)? {
                    ensure!(!self.stop.load(Ordering::Relaxed), "操作已取消");
                    let child = child?;
                    let meta = child.path().symlink_metadata()?;
                    ensure!(meta.file_attributes() & 0x400 == 0, "检测到链接，已停止");
                    if meta.is_dir() {
                        folders.push(child.path());
                    } else if supported(&child.path()) {
                        children.push(child.path());
                    }
                }
            }
            for child in distinct(children) {
                ensure!(pending.len() + count < 128, "压缩包过多，请分批处理");
                let src = Source::new(&child);
                validate_name(&src.stem)?;
                let next = child.with_file_name(&src.stem);
                let d = tempfile::tempdir_in(child.parent().context("目录无效")?)?;
                let next = unique_move(d.path(), &next)?;
                pending.push((child, next, depth + 1));
            }
        }
        ensure!(!self.stop.load(Ordering::Relaxed), "操作已取消");
        unique_move(staging.path(), &dest.join(source.stem))
    }
}
