use super::*;
use std::path::Path;

#[test]
fn smart_command_password_cancel_retry_and_delete() -> Result<()> {
    for (format, method) in [("zip", "Deflate"), ("7z", "LZMA2")] {
        let (d, mut pack) = setup();
        pack.format = format.into();
        pack.method = method.into();
        pack.output.set_extension(format);
        let archive = job("密码 abc").pack(&pack)?;
        for pass in ["", "wrong"] {
            assert!(
                job(pass)
                    .smart_command(&archive, true)
                    .unwrap_err()
                    .is::<PasswordRequired>()
            );
            assert!(archive.exists());
        }
        let stop = AtomicBool::new(true);
        let cancelled = Job {
            stop: &stop,
            ..job("密码 abc")
        };
        assert!(cancelled.smart_command(&archive, true).is_err());
        assert!(archive.exists());
        job("密码 abc").smart_command(&archive, true)?;
        assert!(!archive.exists());
        assert_eq!(
            fs::read(d.path().join("相册 文档 (2)/你好.txt"))?,
            b"Hello!"
        );
    }
    Ok(())
}
#[test]
fn smart_command_rejects_bad_input() -> Result<()> {
    let d = tempfile::tempdir()?;
    let f = d.path().join("损坏 密码.zip");
    fs::write(&f, b"bad")?;
    for path in [Path::new(""), &f] {
        let e = job("").smart_command(path, true).unwrap_err();
        assert!(!e.is::<PasswordRequired>());
    }
    assert_eq!(fs::read(f)?, b"bad");
    Ok(())
}

fn job(password: &str) -> Job<'_> {
    static STOP: AtomicBool = AtomicBool::new(false);
    Job {
        stop: &STOP,
        progress: &|_| {},
        password,
    }
}
fn setup() -> (tempfile::TempDir, Pack) {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("相册 文档");
    fs::create_dir(&src).unwrap();
    fs::write(src.join("你好.txt"), "Hello!").unwrap();
    image::RgbImage::new(16, 24)
        .save(src.join("插画.png"))
        .unwrap();
    let p = Pack {
        inputs: vec![src],
        output: d.path().join("档案.7z"),
        format: "7z".into(),
        method: "ZSTD".into(),
        level: 5,
        hide: true,
    };
    (d, p)
}
#[test]
fn zstd_7z_and_zip() -> Result<()> {
    let (_d, mut p) = setup();
    for ext in ["7z", "zip"] {
        p.format = ext.into();
        p.output.set_extension(ext);
        let j = job("");
        let path = j.pack(&p)?;
        let entries = j.list(&path)?;
        assert!(
            entries
                .iter()
                .any(|e| e.method.to_lowercase().contains("zstd"))
        );
        assert!(entries.iter().any(|e| e.dir && e.path == "相册 文档"));
        let (_, w, h) = j.preview(&path, "相册 文档/插画.png")?;
        assert_eq!((w, h), (16, 24));
        let extracted = j.extract(&path, None, &[])?;
        assert_eq!(extracted.file_name().unwrap(), "相册 文档 (2)");
        assert_eq!(fs::read_to_string(extracted.join("你好.txt"))?, "Hello!");
        fs::remove_dir_all(&extracted)?;
        assert!(j.pack(&p).is_err());
    }
    Ok(())
}
#[test]
fn encrypted_archives() -> Result<()> {
    let (d, mut p) = setup();
    for (ext, method) in [("7z", "LZMA2"), ("zip", "Deflate")] {
        p.format = ext.into();
        p.method = method.into();
        p.output.set_extension(ext);
        let j = job("密码 test 42");
        let path = j.pack(&p)?;
        assert!(job("wrong").extract(&path, None, &[]).is_err());
        if ext == "7z" {
            assert!(job("").list(&path).is_err());
        }
        assert!(j.list(&path)?.iter().any(|e| e.encrypted));
        let root = j.extract(&path, Some(d.path()), &["相册 文档/插画.png".to_string()])?;
        assert!(root.join("插画.png").exists());
        assert!(!root.join("你好.txt").exists());
    }
    Ok(())
}
#[test]
fn multi_root_and_selection() -> Result<()> {
    let (d, mut p) = setup();
    p.inputs.push(d.path().join("其他.txt"));
    fs::write(&p.inputs[1], "ok")?;
    let j = job("");
    let a = j.pack(&p)?;
    let root = j.extract(&a, None, &[])?;
    assert_eq!(root, d.path().join("档案"));
    assert!(root.join("其他.txt").exists());
    assert!(root.join("相册 文档/你好.txt").exists());
    let dest = d.path().join("自定");
    fs::create_dir(&dest)?;
    j.extract(&a, Some(&dest), &["相册 文档".into()])?;
    assert!(dest.join("相册 文档/插画.png").exists());
    assert!(!dest.join("其他.txt").exists());
    Ok(())
}
#[test]
fn rar_read() -> Result<()> {
    let d = tempfile::tempdir()?;
    let path = Path::new("tests/sample.rar").canonicalize()?;
    let j = job("");
    assert_eq!(j.list(&path)?[0].path, "sample.txt");
    let f = j.extract(&path, Some(d.path()), &[])?;
    assert_eq!(fs::read_to_string(f)?, "ClearZip RAR test");
    Ok(())
}
#[test]
fn paths_and_cancel() {
    for s in [
        "../a",
        "D:/abc",
        "a/b:stream",
        "NUL.txt",
        "/root",
        "a/../b",
        r"\\server\file",
        "a/abc.",
    ] {
        assert!(validate_name(s).is_err());
    }
    let (_d, p) = setup();
    let cancel = AtomicBool::new(true);
    let j = Job {
        stop: &cancel,
        ..job("")
    };
    assert!(j.pack(&p).is_err());
    assert!(!p.output.exists());
}
#[test]
fn long_selection_exceeds_command_line_limit() -> Result<()> {
    let (d, p) = setup();
    let mut chosen = Vec::new();
    for i in 0..250 {
        let name = format!("文档_{i:04}_{}.txt", "x".repeat(132));
        fs::write(p.inputs[0].join(&name), format!("No. {i}"))?;
        chosen.push(format!("相册 文档/{name}"));
    }
    assert!(chosen.iter().map(String::len).sum::<usize>() > 32767);
    let j = job("");
    let a = j.pack(&p)?;
    let root = j.extract(&a, Some(d.path()), &chosen)?;
    assert_eq!(fs::read_dir(root)?.count(), chosen.len());
    Ok(())
}
#[test]
fn nested_document_and_plain_text() -> Result<()> {
    let (dir, mut p) = setup();
    let j = job("");
    let root = dir.path().join("word");
    fs::create_dir(&root)?;
    fs::write(
        root.join("document.xml"),
        "<w:body><w:p><w:r><w:t>预览 &amp; 阅读</w:t></w:r></w:p></w:body>",
    )?;
    let doc = Pack {
        inputs: vec![root],
        output: dir.path().join("document.zip"),
        format: "zip".into(),
        method: "Deflate".into(),
        level: 5,
        hide: false,
    };
    let zip = j.pack(&doc)?;
    fs::rename(zip, p.inputs[0].join("测试.docx"))?;
    p.hide = false;
    let file = j.pack(&p)?;
    assert_eq!(j.text_preview(&file, "相册 文档/你好.txt")?.0, "Hello!");
    assert_eq!(
        j.text_preview(&file, "相册 文档/测试.docx")?.0,
        "预览 & 阅读\n"
    );
    Ok(())
}
#[test]
fn thumbnails_encrypted_and_plain() -> Result<()> {
    for (ext, pass) in [
        ("zip", "中文密码"),
        ("7z", "中文密码"),
        ("zip", ""),
        ("7z", ""),
    ] {
        let (_dir, mut pack) = setup();
        pack.format = ext.into();
        pack.output.set_extension(ext);
        image::RgbImage::new(1200, 600).save(pack.inputs[0].join("横幅.png"))?;
        let j = job(pass);
        let file = j.pack(&pack)?;
        let png = STANDARD.decode(j.thumbnail(&file, "相册 文档/横幅.png")?)?;
        let image = image::load_from_memory(&png)?;
        assert_eq!((image.width(), image.height()), (384, 192));
        assert_eq!(j.text_preview(&file, "相册 文档/你好.txt")?.0, "Hello!");
        let root = j.extract(&file, None, &[])?;
        assert_eq!(fs::read_to_string(root.join("你好.txt"))?, "Hello!");
    }
    Ok(())
}

#[test]
fn html_has_embedded_formats() {
    let html = crate::html();
    assert!(!html.contains("FORMAT_ICONS"));
    assert!(html.contains(concat!("v", env!("CARGO_PKG_VERSION"))));
    assert!(html.contains("id=\"viewGrid\""));
    for ext in EXT {
        assert!(html.contains(&format!(r#""{ext}":"iVBOR"#)));
    }
}
#[test]
fn stream_formats() -> Result<()> {
    let dir = tempfile::tempdir()?;
    fs::write(dir.path().join("sample.txt"), "GlassZip")?;
    let j = job("");
    for (format, ext) in [
        ("gzip", "gz"),
        ("bzip2", "bz2"),
        ("xz", "xz"),
        ("zstd", "zst"),
        ("tar", "tar"),
    ] {
        let file = dir.path().join(format!("sample.txt.{ext}"));
        let dest = dir.path().join(ext);
        fs::create_dir(&dest)?;
        j.run(
            j.cmd("a", Extended)?
                .current_dir(dir.path())
                .arg(format!("-t{format}"))
                .arg(&file)
                .arg("sample.txt"),
        )?;
        let name = &j.list(&file)?[0].path;
        assert_eq!(name, "sample.txt");
        assert_eq!(j.text_preview(&file, name)?.0, "GlassZip");
        let output = j
            .extract(&file, Some(&dest), std::slice::from_ref(name))
            .with_context(|| format!("format {format}"))?;
        assert_eq!(fs::read_to_string(output)?, "GlassZip");
        let saved = j
            .smart(&file, None, true)
            .with_context(|| format!("smart delete {format}"))?;
        assert_eq!(fs::read_to_string(saved)?, "GlassZip");
        assert!(!file.exists());
    }
    Ok(())
}

#[test]
fn drag_nested_and_duplicate_names() -> Result<()> {
    for (ext, password) in [("zip", "密码"), ("7z", "")] {
        let (dir, mut p) = setup();
        p.format = ext.into();
        p.output.set_extension(ext);
        let other = dir.path().join("另一个目录");
        fs::create_dir(&other)?;
        fs::write(other.join("你好.txt"), "Second")?;
        p.inputs.push(other);
        let job = job(password);
        let archive = job.pack(&p)?;
        let before = fs::read(&archive)?;
        let temp = tempfile::tempdir()?;
        let files = job.export(
            &archive,
            temp.path(),
            &["相册 文档/你好.txt".into(), "另一个目录/你好.txt".into()],
        )?;
        assert_eq!(files.len(), 2);
        let mut contents = files
            .iter()
            .map(fs::read_to_string)
            .collect::<std::io::Result<Vec<_>>>()?;
        contents.sort();
        assert_eq!(contents, ["Hello!", "Second"]);
        assert!(temp.path().join("files/你好 (2).txt").is_file());
        let temp = tempfile::tempdir()?;
        let dirs = job.export(
            &archive,
            temp.path(),
            &["相册 文档".into(), "相册 文档/插画.png".into()],
        )?;
        assert_eq!(dirs.len(), 1);
        assert!(dirs[0].join("插画.png").is_file());
        assert_eq!(before, fs::read(archive)?);
    }
    Ok(())
}
#[test]
fn drag_cancel_invalid_and_rar() -> Result<()> {
    let j = job("");
    let file = Path::new("tests/sample.rar").canonicalize()?;
    for invalid in [vec![], vec!["../sample.txt".into()], vec!["missing".into()]] {
        let temp = tempfile::tempdir()?;
        assert!(j.export(&file, temp.path(), &invalid).is_err());
    }
    let stop = AtomicBool::new(true);
    let cancel = Job {
        stop: &stop,
        ..job("")
    };
    let items = ["sample.txt".to_string()];
    let temp = tempfile::tempdir()?;
    assert!(cancel.export(&file, temp.path(), &items).is_err());
    let temp = tempfile::tempdir()?;
    let paths = j.export(&file, temp.path(), &items)?;
    assert_eq!(fs::read_to_string(&paths[0])?, "ClearZip RAR test");
    Ok(())
}

#[test]
fn smart_delete_and_failure_guards() -> Result<()> {
    let (d, mut p) = setup();
    for (ext, method) in [("7z", "LZMA2"), ("zip", "Deflate")] {
        p.format = ext.into();
        p.method = method.into();
        p.output.set_extension(ext);
        let j = job("密码 abc");
        let path = j.pack(&p)?;
        let stop = AtomicBool::new(true);
        assert!(
            Job {
                stop: &stop,
                ..job("")
            }
            .smart(&path, None, true)
            .is_err()
        );
        assert!(job("wrong").smart(&path, None, true).is_err());
        assert!(j.smart(&path, Some(d.path()), true).is_err());
        assert!(
            j.extract_to(&path, None, &["相册 文档/你好.txt".into()], true, true)
                .is_err()
        );
        assert!(path.is_file());
        let output = j.smart(&path, None, true)?;
        assert!(!path.exists());
        assert_eq!(fs::read_to_string(output.join("你好.txt"))?, "Hello!");
    }
    fs::write(&p.output, "not an archive")?;
    assert!(job("").smart(&p.output, None, true).is_err());
    assert!(p.output.is_file());
    Ok(())
}
#[test]
fn split_rar_continuation_and_missing() -> Result<()> {
    let d = tempfile::tempdir()?;
    let first = d.path().join("资料.PART01.RAR");
    let second = d.path().join("资料.PART02.RAR");
    let unrelated = d.path().join("资料.PART04.RAR");
    let j = job("");
    fs::copy("tests/split.part02.rar", &second)?;
    assert!(
        j.smart(&second, None, true)
            .unwrap_err()
            .to_string()
            .contains("首卷")
    );
    fs::rename(&second, &unrelated)?;
    fs::copy("tests/split.part01.rar", &first)?;
    assert!(j.smart(&first, None, true).is_err());
    assert!(first.exists() && unrelated.exists());
    fs::copy("tests/split.part02.rar", &second)?;
    assert_eq!(j.list(&second)?[0].path, "sample.txt");
    assert_eq!(
        j.read_item(&second, "sample.txt")?,
        b"GlassZip split RAR test\r\n"
    );
    let paths = distinct(vec![
        second.clone(),
        first.clone(),
        second.clone(),
        d.path().join("abc.zip"),
    ]);
    assert_eq!(paths.len(), 2);
    let f = j.smart(&paths[0], None, true)?;
    assert_eq!(fs::read(f)?, b"GlassZip split RAR test\r\n");
    assert!(!first.exists() && !second.exists() && unrelated.exists());
    Ok(())
}
#[test]
fn numbered_volumes_and_batch_destination() -> Result<()> {
    let (d, mut p) = setup();
    let j = job("");
    let dest = d.path().join("目标");
    fs::create_dir(&dest)?;
    p.inputs.push(d.path().join("其他.txt"));
    fs::write(&p.inputs[1], "ok")?;
    for ext in ["zip", "7z"] {
        p.format = ext.into();
        p.output.set_extension(ext);
        let archive = j.pack(&p)?;
        let raw = fs::read(&archive)?;
        let a = archive.with_extension(format!("{ext}.001"));
        let b = archive.with_extension(format!("{ext}.002"));
        fs::write(&a, &raw[..raw.len() / 2])?;
        assert!(j.smart(&a, None, true).is_err() && a.exists());
        fs::write(&b, &raw[raw.len() / 2..])?;
        assert_eq!(
            distinct(vec![a.clone(), b.clone(), archive.clone()]).len(),
            2
        );
        let root = j.smart(&b, Some(&dest), false)?;
        assert_eq!(
            root,
            dest.join(if ext == "zip" { "档案" } else { "档案 (2)" })
        );
        assert_eq!(fs::read(root.join("其他.txt"))?, b"ok");
        assert!(a.exists() && b.exists());
        j.smart(&b, None, true)?;
        assert!(archive.exists() && !a.exists() && !b.exists());
    }
    Ok(())
}
#[test]
fn delete_never_follows_replacement() -> Result<()> {
    let d = tempfile::tempdir()?;
    let p = d.path().join("sample.rar");
    fs::copy("tests/sample.rar", &p)?;
    let source = Source::new(&p);
    let pinned = source.pin(Pinned::open(p.clone())?, &job("").inspect(&source)?.1)?;
    fs::rename(&p, d.path().join("old.rar"))?;
    fs::write(&p, "new")?;
    assert!(Pinned::delete(pinned, &AtomicBool::new(false)).is_err());
    assert_eq!(fs::read(&p)?, b"new");
    Ok(())
}

#[test]
fn three_layers_and_recursive_destinations() -> Result<()> {
    let (d, mut p) = setup();
    let j = job("");
    let inner = j.pack(&p)?;
    p.inputs = vec![inner];
    p.output = d.path().join("中间.zip");
    p.format = "zip".into();
    let mid = j.pack(&p)?;
    p.inputs = vec![mid];
    p.output = d.path().join("外层.zip");
    let outer = j.pack(&p)?;
    let (a, child) = j.open_child(&outer, "中间.zip")?;
    let (b, nested) = j.open_child(&child, "档案.7z")?;
    assert_eq!(j.text_preview(&nested, "相册 文档/你好.txt")?.0, "Hello!");
    assert!(j.open_child(&child, "../档案.7z").is_err());
    drop((a, b));
    assert!(!child.exists() && !nested.exists());
    let out = j.expand_tree(&outer, d.path())?;
    assert_eq!(
        fs::read(out.join("中间/档案/相册 文档/你好.txt"))?,
        b"Hello!"
    );
    assert!(
        outer.is_file() && out.join("中间.zip").is_file() && out.join("中间/档案.7z").is_file()
    );
    assert_ne!(j.expand_tree(&outer, d.path())?, out);
    Ok(())
}

#[test]
fn nested_password_and_rollback() -> Result<()> {
    let (d, mut p) = setup();
    let inner = job("inside").pack(&p)?;
    p.inputs = vec![inner];
    p.output = d.path().join("outer.7z");
    let outer = job("outside").pack(&p)?;
    let (_temp, child) = job("outside").open_child(&outer, "档案.7z")?;
    assert!(job("").list(&child).unwrap_err().is::<PasswordRequired>());
    assert!(!job("inside").list(&child)?.is_empty());
    assert!(
        job("outside")
            .expand_tree(&outer, d.path())
            .unwrap_err()
            .to_string()
            .contains("逐层")
    );
    assert!(!d.path().join("outer").exists() && outer.exists());
    Ok(())
}
#[test]
fn progress_across_pipe_boundaries() -> Result<()> {
    let seen = std::sync::Mutex::new(Vec::new());
    let mut bytes = vec![b' '; 4095];
    bytes.extend(b"42% 42% text % 65% 100%");
    read_messages(&bytes[..], &|n| seen.lock().unwrap().push(n))?;
    assert_eq!(seen.into_inner().unwrap(), vec![42, 65, 100]);
    Ok(())
}

#[test]
fn open_embedded_rar_from_second_part() -> Result<()> {
    let (_d, mut p) = setup();
    p.inputs = vec![
        Path::new("tests/split.part01.rar").canonicalize()?,
        Path::new("tests/split.part02.rar").canonicalize()?,
    ];
    let j = job("");
    let outer = j.pack(&p)?;
    let (_temp, child) = j.open_child(&outer, "split.part02.rar")?;
    assert!(child.with_file_name("split.part01.rar").is_file());
    assert!(!j.list(&child)?.is_empty());
    Ok(())
}
