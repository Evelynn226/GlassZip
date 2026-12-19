use super::*;
use std::path::Path;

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
    }
    Ok(())
}
