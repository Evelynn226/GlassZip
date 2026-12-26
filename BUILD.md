# GlassZip v0.8.0 源码构建

本包对应 v0.8.0 安装版，右键智能解压使用独立的玻璃进度窗。完整解压后，在包含 `Cargo.toml` 和本文件的目录中打开 PowerShell。

## 环境

- Windows 11 x64、Rust MSVC 工具链。本次验证使用 Rust 1.100.1，目标为 x86_64-pc-windows-msvc。
- 安装 Visual Studio Build Tools 的「使用 C++ 的桌面开发」和 Windows SDK。生成新版右键菜单包需要 SDK 的 MakeAppx.exe。
- 运行界面需要 WebView2。首次构建时 Cargo 需要联网获取 Cargo.lock 锁定的依赖，包括 Git 仓库中的玻璃渲染库。
- UI、图标及图像资源已包含在工程中，常规编译无需 Node.js 或 Python。

## 编译和测试

~~~powershell
cargo build --workspace --release --locked
cargo test --workspace --release --locked
~~~

上面的测试默认跳过需要访问 GitHub 的在线组件下载测试。如需单独运行，可执行 `cargo test --release --locked live_release_test -- --ignored --nocapture`。

主程序、右键菜单 DLL 和图标 DLL 位于 `target/release`，运行时请保留同目录下的 `engine`。构建不会自动安装系统扩展，安装方式见 README.md。

## 目录

- `src` 为 Rust 主程序，`ui` 为界面，`assets` 为图标与图像资源。
- `shell` 和 `icons` 分别提供右键菜单和文件图标扩展，`package` 为菜单清单及资源。
- `tests` 为测试样本，`tools` 中的可选 Python 工具使用 Pillow 和 NumPy。
- `engine` 包含构建需要的两套 x64 引擎二进制文件及许可。对应的上游源码归档位于 `third-party`，版本和许可详情见 THIRD-PARTY-NOTICES.txt。

密码库实现位于 `src/vault.rs`，使用 Windows DPAPI。多级解压与包内浏览位于 `src/nested.rs`。

拖出逻辑位于 src/drag_out.rs，包内文件选择与手势处理位于 ui/app.js。离线测试覆盖 Windows 文件夹多选拖放、同名文件和加密包。

分卷定位与原包删除见 src/volumes.rs。测试样本 tests/split.part01.rar 和 tests/split.part02.rar 是本项目生成的双卷测试文件。更新右键命令时也要重新部署 glasszip_shell.dll，请勿跳过此 DLL。

## 生成安装包

使用 Inno Setup 6.5 或以上版本生成中文安装程序。在项目根目录运行以下命令，按实际位置调整 ISCC 路径。

~~~powershell
.\release.ps1 -InstallerOnly -InnoCompiler 'C:\Program Files (x86)\Inno Setup 6\ISCC.exe'
~~~

输出文件为 `dist\GlassZip-0.8.0-Setup-x64.exe`。安装程序会清理旧版 GlassZip 的自启项。首次安装或升级时，请从安装向导选择菜单集成，避免将系统菜单注册到临时构建目录。

## 可选工具

应用图标和网格文件夹图标的 SVG 源文件在 assets 中，可用 Pillow 和 resvg-py 运行 tools/brand.py 重新导出。浏览器交互测试需要 Chrome 和 Playwright，在根目录执行 node tests/browser.cjs。
