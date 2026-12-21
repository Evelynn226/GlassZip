# GlassZip

GlassZip 是一款使用 Rust 编写的 Windows 压缩包管理器。它支持常见格式、压缩包浏览和文件预览，并提供可调节的实时玻璃外观。

![GlassZip 深色玻璃界面与压缩包缩略图](docs/images/GlassZip-showcase.webp)

> 展示图由 GlassZip v0.6.0 实际运行界面截取，包含深色主题、实时玻璃效果和格式缩略图。

## 功能

- 打开和解压 ZIP、7Z、RAR、TAR、GZ、BZ2、XZ、ZST 等常见格式。程序自带压缩引擎，无需另外安装解压软件。
- 新建 7Z 和 ZIP 压缩包。支持 7Z 的 ZSTD、LZMA2，以及 ZIP 的 ZSTD、Deflate。
- 双击打开压缩包并浏览文件。列表和网格视图可切换，图片缩略图大小可调。
- 在压缩包中预览图片和文本，支持空格键预览以及从包内拖出文件。
- 提供浅色、深色和跟随系统主题。玻璃效果、雾化程度、折射、饱和度、色调、字体和字号均可调整。
- Windows 11 和经典文件管理器右键菜单支持智能解压、选择目标位置、添加到压缩包等操作。
- 多选压缩包后可分别解压，也能识别常见 RAR、7Z 和 ZIP 分卷。
- 可选开机静默启动到系统托盘。

## 下载和运行

目前发布版本为 **v0.6.0**。从 [GitHub Releases](../../releases/latest) 下载 `GlassZip-0.6.0-win-x64.zip`，将压缩包完整解压到固定目录，然后运行 `GlassZip.exe`。请保留同目录下的 `engine` 文件夹。

运行界面需要 Windows 11 x64 和 WebView2 运行时。新版右键菜单需要 Windows 11。初次注册时运行 `Install-Menu.cmd` 并在 Windows 提示时确认；移除菜单可运行 `Remove-Menu.cmd`。菜单安装不会自动更改系统默认应用。

## 快捷操作

| 操作 | 说明 |
| --- | --- |
| `Ctrl + O` | 打开一个或多个压缩包 |
| `Ctrl + N` | 新建压缩包 |
| 双击包内文件 | 预览图片或支持的文本 |
| 空格键 | 打开或关闭预览 |
| `←` / `→` | 切换上一个或下一个可预览文件 |
| `Ctrl + A` | 全选当前包内项目 |
| `Backspace` | 返回包内上一级目录 |

文件管理器自定义命令可使用以下参数：

```text
GlassZip.exe --smart {selection}
GlassZip.exe --extract {selection}
GlassZip.exe --smart-delete {selection}
GlassZip.exe --separate {selection}
GlassZip.exe --add {selection}
```

`--smart-delete` 仅支持单个压缩包。解压成功后会永久删除原包和对应分卷，不经过回收站。

## 从源码构建

需要 Windows x64、Rust MSVC 工具链、Visual Studio C++ Build Tools、Windows SDK 和 WebView2。构建菜单包还需要 Windows SDK 的 `MakeAppx.exe`。首次构建可能需要下载 Cargo 锁定的依赖。

```powershell
cargo build --workspace --release --locked
cargo test --workspace --release --locked
cargo clippy --release --workspace --locked --all-targets -- -D warnings
```

运行 `release.ps1` 可生成 Windows 发布包。第三方组件版本和许可说明见 [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt) 及各引擎目录中的许可文件。

## 许可

第三方组件和随包引擎的许可信息见 [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt)。
