#[path = "src/formats.rs"]
mod formats;
fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    // Keep the redistributable beside both cargo run builds and packaged builds.
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let dest = out
        .ancestors()
        .find(|p| p.ends_with("build"))
        .unwrap()
        .parent()
        .unwrap()
        .join("engine");
    std::fs::create_dir_all(&dest).unwrap();
    println!("cargo:rerun-if-changed=engine");
    for dir in ["", "standard"] {
        std::fs::create_dir_all(dest.join(dir)).unwrap();
        for item in std::fs::read_dir(std::path::Path::new("engine").join(dir)).unwrap() {
            let item = item.unwrap();
            if item.path().is_file() {
                std::fs::copy(item.path(), dest.join(dir).join(item.file_name())).unwrap();
            }
        }
    }
    println!("cargo:rerun-if-changed=assets/formats");
    println!("cargo:rerun-if-changed=src/formats.rs");
    let mut res = winresource::WindowsResource::new();
    let mut icons = String::from("&[");
    for (i, ext) in formats::EXT.iter().enumerate() {
        res.set_icon_with_id(&format!("assets/formats/{ext}.ico"), &(101 + i).to_string());
        icons.push_str(&format!(r#"("{ext}", include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"),"/assets/formats/{ext}.png")).as_slice()),"#));
    }
    icons.push(']');
    std::fs::write(out.join("format_icons.rs"), icons).unwrap();
    res.set_icon("assets/app.ico")
        .set("FileDescription", "GlassZip")
        .set("ProductName", "GlassZip")
        .compile()
        .expect("无法编译 Windows 图标");
}
