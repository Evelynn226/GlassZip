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
    println!("cargo:rerun-if-changed=Cargo.lock");
    let lock = std::fs::read_to_string("Cargo.lock").unwrap();
    for (name, var) in [("zip", "ZIP_VERSION"), ("zstd-sys", "ZSTD_VERSION")] {
        let prefix = format!("name = \"{name}\"\nversion = \"");
        let version = lock
            .replace("\r\n", "\n")
            .split_once(&prefix)
            .unwrap()
            .1
            .split('"')
            .next()
            .unwrap()
            .to_owned();
        println!(
            "cargo:rustc-env={var}={}",
            version
                .rsplit('+')
                .next()
                .unwrap()
                .trim_start_matches("zstd.")
        );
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
        .append_rc_content(
            r#"
#define DS_SETFONT 0x40
#define DS_MODALFRAME 0x80
#define DS_CENTER 0x800
#define WS_POPUP 0x80000000
#define WS_CAPTION 0x00C00000
#define WS_SYSMENU 0x00080000
#define SS_PATHELLIPSIS 0x8000
#define SS_NOPREFIX 0x80
#define ES_AUTOHSCROLL 0x80
#define ES_PASSWORD 0x20
#define IDOK 1
#define IDCANCEL 2
201 DIALOGEX 0, 0, 260, 100
STYLE DS_SETFONT | DS_MODALFRAME | DS_CENTER | WS_POPUP | WS_CAPTION | WS_SYSMENU
CAPTION "GlassZip"
FONT 9, "Microsoft YaHei UI"
BEGIN
    LTEXT "", 1001, 12, 9, 236, 12, SS_PATHELLIPSIS | SS_NOPREFIX
    LTEXT "", 1002, 12, 25, 236, 12
    EDITTEXT 1003, 12, 41, 236, 18, ES_AUTOHSCROLL | ES_PASSWORD
    DEFPUSHBUTTON "解压", IDOK, 128, 71, 56, 18
    PUSHBUTTON "取消", IDCANCEL, 192, 71, 56, 18
END
"#,
        )
        .set("FileDescription", "GlassZip")
        .set("ProductName", "GlassZip")
        .compile()
        .expect("无法编译 Windows 图标");
}
