# GlassZip

**Windows 11 上的玻璃质感压缩包管理器** · Rust · x64
打开压缩包，按空格预览图片或文档，把需要的文件直接拖到桌面。想解压整个包，也可以在资源管理器里右键完成。

![GlassZip v0.7.1 深色玻璃窗口，网格中显示文件夹和四张山景插画缩略图](docs/images/GlassZip-showcase.jpg)

<details>
<summary>复现图中的玻璃效果</summary>

选择深色模式，开启玻璃效果。将磨砂度设为 35%，折射度设为 75%，饱和度设为 74%，染色强度和底色浓度均设为 37%，色调设为 214°。窗口会透出背后的颜色，配合蓝绿色渐变背景效果更明显。

</details>

## 安装

1. 从本仓库的 **Releases** 下载 `GlassZip-Setup-x64.exe`，选择安装目录。界面需要 Microsoft Edge WebView2 运行时。
2. 按需勾选经典右键菜单和 Windows 11 新版右键菜单。新版菜单使用未签名的本地扩展包，注册时需要确认 Windows 管理员提示。
3. 如需双击打开压缩包，在 GlassZip 的 **设置 → 系统集成 → 设置默认应用** 中选择要关联的格式。

GlassZip 自带压缩引擎，不随系统启动，不显示托盘图标。关闭窗口后程序退出。升级安装会清理旧版的开机启动项，保留个人设置。

## 浏览与预览

- **按图找文件**　切换列表或网格视图，拖动滑块调整缩略图大小。从空白处按住左键拖动框选，一次拖出多个文件或文件夹。
- **快速预览**　选中文件按空格，查看图片、纯文本或 DOCX、ODT 的正文。用方向键切换文件，再按空格关闭预览。
- **调节玻璃效果**　选择浅色、深色或跟随系统，调整磨砂度、折射、饱和度、色调和底色浓度。也可以关闭玻璃效果，单独设置字体和字号。

| 操作 | 支持范围 |
| --- | --- |
| 打开与解压 | ZIP、7Z、RAR、TAR、GZ、BZ2、XZ、ZST |
| 创建压缩包 | 7Z 支持 ZSTD、LZMA2，ZIP 支持 ZSTD、Deflate |
| 分卷解压 | 常见的 `.part01.rar`、`.7z.001`、`.zip.001`，请将同组分卷放在同一目录 |

## 资源管理器右键菜单

| 命令 | 用法 |
| --- | --- |
| 智能解压 | 在原目录后台解压。包内只有一个顶层文件或文件夹时直接释放，多个项目时自动创建以压缩包命名的目录 |
| 智能解压并删除 | 完成解压和校验后，永久删除原包及对应分卷 |
| 解压到… | 选择目标位置 |
| 分别解压到… | 多选压缩包，选择一个目标目录，对每个包分别执行智能解压 |
| 添加到压缩包… | 选中文件或文件夹，设置格式、算法和压缩选项 |

> [!WARNING]
> **智能解压并删除** 不经过回收站。如需保留原包，请选择 **智能解压**。

两个智能解压命令都不打开主窗口，遇到加密包时会单独询问密码。失败信息保存在 `%USERPROFILE%\.glasszip\last-error.txt`。

安装后仍可在安装目录运行 `Install-Menu.cmd` 注册菜单，或运行 `Remove-Menu.cmd` 移除菜单及相关集成。

<details>
<summary>快捷键与命令行</summary>

| 按键 | 操作 |
| --- | --- |
| `Ctrl + O` / `Ctrl + N` | 打开 / 新建压缩包 |
| `Space` | 打开或关闭预览 |
| `←` / `→` | 预览上一个 / 下一个文件 |
| `Alt + ←` / `Alt + →` | 在包内浏览历史中后退 / 前进 |
| `Backspace` | 返回上一级目录 |
| `Ctrl + A` | 全选 |
| `Ctrl` / `Shift` + 单击 | 切换单项选择 / 连续选择 |

在安装目录打开 PowerShell，将示例路径换成自己的文件路径。

```powershell
.\GlassZip.exe --smart "D:\素材\山海图集.zip"
.\GlassZip.exe --extract "D:\素材\参考.7z"
.\GlassZip.exe --separate "D:\素材\图集.zip" "D:\素材\文档.rar"
.\GlassZip.exe --add "D:\图片" "D:\说明.txt"
```

`--smart` 和 `--smart-delete` 每次处理一个压缩包，失败时返回非零退出码。后者会永久删除解压成功的源文件。

</details>

## 项目初衷
>以图片查看器为例，市面上始终没有一款真正让我满意的软件。
开源软件往往对 AVIF、JXL 等新一代图像格式的支持不够完善，尤其缺乏对 HDR 显示特性的完整支持。同时，部分软件在界面设计、交互细节和动画流畅度上也不尽如人意，还堆砌了许多日常高频使用中并不需要的功能。
另一方面，一些闭源商业软件虽然具备不错的 HDR 显示能力，却让我难以接受其封闭的生态和收费模式。
因此，我决定尝试使用 Rust，从零开始重新打造一系列自己高频使用的软件。
我的理念很简单：不追求大而全，不盲目堆砌功能，只保留真正高频、实用的核心需求。 把更多精力放在性能、交互、视觉设计和细节打磨上。
我希望做出来的软件足够简洁、足够流畅、足够美观。
少一些不必要的功能，多一些恰到好处的体验。

## 🎉同类轻量级Rust重写软件（完善中）
- [GlassClip](https://github.com/Evelynn226/GlassClip) 剪贴板 
- [GlassPulse](https://github.com/Evelynn226/GlassPulse) 性能监控浮窗
- [GlassNote](https://github.com/Evelynn226/GlassNote) 文本代码编辑器
- 🌟 [GlassImage](https://github.com/Evelynn226/GlassImage) 全能图片查看器
- 🌟 [GlassReader](https://github.com/Evelynn226/GlassReader) PDF、MD、EPUB三合一阅读器

## 从源码构建

需要 Rust MSVC、Visual Studio C++ Build Tools、Windows SDK 和 WebView2。生成安装包还需要 Inno Setup 6.5 或更高版本，按实际安装位置调整 `ISCC.exe` 路径。

```powershell
cargo test --workspace --release --locked
.\release.ps1 -InstallerOnly -InnoCompiler "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
```

安装包输出到 `dist`。第三方组件版本、来源及许可见 [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt)。
