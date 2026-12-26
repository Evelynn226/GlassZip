<p align="center">
  <img src="assets/app.png" width="84" alt="">
</p>
<h1 align="center">GlassZip</h1>
<p align="center">
  用 Rust 编写的 Windows 11 压缩包管理器。浏览包内文件，按空格预览，把需要的内容直接拖出来。
</p>
<p align="center">
  <strong>简体中文</strong> · <a href="./README.en.md">English</a>
</p>
<p align="center">
  <a href="#智能解压">智能解压</a> ·
  <a href="#支持格式">支持格式</a> ·
  <a href="#玻璃效果">玻璃效果</a> ·
  <a href="#快捷键">快捷键</a> ·
  <a href="#从源码构建">从源码构建</a>
</p>

<p align="center">
  <img src="docs/images/GlassZip-showcase.jpg" width="100%" alt="GlassZip 深色玻璃窗口，山海图集里有两个文件夹、四幅山景插画和两个内嵌压缩包">
</p>

假如你只想找上图里那张紫色的「月夜」，打开 `山海图集.zip`，选中缩略图按 **空格** 看大图。再按一次空格回到网格，把图片拖到桌面就好。即使它藏在另一个 ZIP 里，也可以双击进去找。

## 项目初衷

收到一份素材包，往往要先弄清楚里面有什么，才知道哪些文件值得留下。为找一张图就把整个包解开，下载目录里很快会多出一堆临时文件夹。

GlassZip 把看图、读文档、查找文件放在同一个窗口里。需要整包解压时，资源管理器的右键菜单就能完成。关闭窗口后程序退出，不在托盘常驻，也不开机自启。

## 安装

1. 在 **Windows 11 x64** 上运行 [GlassZip-0.8.0-Setup-x64.exe](https://github.com/Evelynn226/GlassZip/releases/download/0.8.0/GlassZip-0.8.0-Setup-x64.exe)，选择安装位置。程序自带压缩引擎，界面需要 [WebView2 运行时](https://developer.microsoft.com/zh-cn/microsoft-edge/webview2/)。
2. 按需勾选经典右键菜单或 Windows 11 新版菜单。新版菜单使用未签名的本地扩展包，注册时需要确认管理员提示。
3. 想双击打开压缩包，在 **设置 → 系统集成 → 设置默认应用** 中为所需格式选择 GlassZip。

<details>
<summary>安装后补注册或移除右键菜单</summary>

在安装目录中运行 `Install-Menu.cmd` 注册菜单，或运行 `Remove-Menu.cmd` 移除菜单及相关集成。如果菜单仍指向另一份 GlassZip，请先从旧目录移除注册，再从新目录注册。

</details>

## 浏览与预览

- **按图找文件。** 网格视图用缩略图展示图片，按住 `Ctrl` 滚动滚轮可调节大小。列表视图便于比较大小、压缩方式和修改时间。在设置中可以固定默认视图，也可以记住上次选择。
- **在当前目录里搜索。** 输入文件名的一部分，搜索范围包括子目录。选中一项按空格预览，用 `←` 和 `→` 切换可预览的文件。
- **一次拖出多个项目。** 从空白处按住左键框选，拖到边缘可继续滚动。把选中的文件或文件夹拖到资源管理器，原包保持不变。

### 压缩包里的压缩包

**只看其中一层**　双击内层压缩包，或选中后按 `Enter`。点击「外层压缩包」可回到原来的目录和搜索位置。在内层执行智能解压，文件会保存到最外层压缩包旁边。

**一次展开多层**　取消所有选择，点击 **智能解压旁的箭头 → 多级解压到…**。GlassZip 会在目标位置创建独立文件夹，保留外层和内层压缩包。不同层使用不同密码时，请逐层打开，分别输入密码。

<details>
<summary>多级解压与预览的大小限制</summary>

| 操作 | 限制 |
| --- | --- |
| 逐层浏览 | 最多打开 8 层内嵌压缩包，每个内包或同组分卷合计不超过 8 GiB |
| 多级解压 | 含外层最多 8 层、128 个压缩包、10 万个项目，按包内目录记录累计不超过 16 GiB |
| 文件预览 | 纯文本不超过 2 MiB，图片、DOCX 和 ODT 不超过 64 MiB |

浏览内包时，GlassZip 会将选中的内包提取到临时目录，返回外层或关闭窗口时清理。请为解压后的内容预留磁盘空间。

</details>

## 智能解压

在资源管理器里右键点击 `山海图集.zip`，选择 **智能解压**。如果里面只有一个文件或文件夹，GlassZip 就把它直接放在原包旁边。如果有多个顶层项目，它们会一起放进 `山海图集` 文件夹。遇到重名时自动加上序号，保留已有文件。

<p align="center">
  <img src="docs/images/smart.webp" width="560" alt="智能解压的独立玻璃进度窗，显示压缩包名称、26% 进度和取消按钮">
</p>

从右键菜单启动智能解压时，只显示进度小窗。按 `Esc` 或点击「取消」可中止任务，成功后窗口自动关闭。

| 右键命令 | 适合的场景 |
| --- | --- |
| 智能解压 | 在原包旁边展开，自动判断是否需要新建文件夹 |
| 解压到… | 自己选择保存位置 |
| 分别解压到… | 多选几个包，选一次目标目录，逐包智能解压 |
| 添加到压缩包… | 选中文件和文件夹，设置格式、压缩等级和密码 |
| 智能解压并删除 | 整包解压并校验成功后，永久删除原包及对应分卷 |

> [!WARNING]
> 「智能解压并删除」会跳过回收站。如果还要保留原包，请选择「智能解压」。

## 支持格式

| 用途 | 格式与算法 |
| --- | --- |
| 浏览与解压 | ZIP、7Z、RAR、TAR、GZ、BZ2、XZ、ZST |
| 新建压缩包 | ZIP 支持 Deflate、Zstandard，7Z 支持 LZMA2、Zstandard |
| 分卷解压 | `.part01.rar`、`.7z.001`、`.zip.001` 等。请把同组分卷放在同一文件夹 |
| 图片预览 | JPEG、PNG、WebP、GIF、BMP、ICO |
| 文字预览 | TXT、Markdown、CSV、JSON、源代码等，以及 DOCX 和 ODT 的纯文本正文 |

**给别人发文件时**，优先选择 ZIP + Deflate，兼容性更好。选择 Zstandard 时，请确认接收方的解压工具支持该算法。RAR 仅支持读取和解压。

在 **设置 → 组件更新** 中可以检查上游稳定版。两个独立压缩引擎支持在应用内更新，ZIP 读写库及其 Zstandard 组件随 GlassZip 更新。

## 密码管理器

在 **设置 → 密码管理器** 中添加、编辑或删除常用密码。新建压缩包或解压时，可以从列表中选取密码。勾选「记住密码」后，GlassZip 会在操作成功后保存密码。下次遇到同一路径的密码提示时，可自动填充，仍需你确认。

> [!NOTE]
> 密码库保存在 `%USERPROFILE%\.glasszip\passwords.dat`，由 Windows 当前用户的 DPAPI 加密，不会上传。同一账户下运行的其他程序也可能解密。更换账户或重装系统后可能无法恢复，请另行备份重要密码。

## 玻璃效果

在 **设置** 中选择浅色、深色或跟随系统。窗口背后的桌面颜色会随窗口移动而变化。字体和字号可以单独调整，关闭玻璃效果后仍然有效。

<p align="center">
  <img src="docs/images/appearance.webp" width="100%" alt="浅色主题的设置面板，展示玻璃效果滑块、字体、字号和默认视图">
</p>

| 想要的效果 | 调整方法 |
| --- | --- |
| 让壁纸颜色透进来 | 降低底色浓度，适当提高饱和度 |
| 减少背景文字干扰 | 提高磨砂度和底色浓度 |
| 突出边缘折射 | 提高折射度，再用染色强度和色调调整颜色 |
| 复现页首主图 | 深色，磨砂度 35%，折射度 75%，饱和度 74%，染色强度 37%，色调 214°，底色浓度 37% |

玻璃效果由 [rf-glass](https://github.com/gelenmedya/rustyfiles/tree/b4c8f759d0224470543a39e00e73caa3fb33f45c/crates/rf-glass) 在本机渲染。部分系统的截图或录屏可能不显示窗口，可暂时关闭玻璃效果。无法捕获背景时，程序会切换到纯色背景。

## 快捷键

| 操作 | 快捷键 |
| --- | --- |
| 打开压缩包 / 新建压缩包 | `Ctrl + O` / `Ctrl + N` |
| 打开文件夹、内层压缩包或预览文件 | `Enter` |
| 打开或关闭预览 | `空格` |
| 预览上一个 / 下一个文件 | `←` / `→` |
| 后退 / 前进 | `Alt + ←` / `Alt + →` |
| 返回上一级，在内层根目录返回外包 | `Backspace` |
| 全选 / 增减单项 / 连续选择 | `Ctrl + A` / `Ctrl + 单击` / `Shift + 单击` |

<details>
<summary>命令行与自定义文件管理器</summary>

在安装目录打开 PowerShell，按需替换示例路径。

```powershell
.\GlassZip.exe --smart "D:\素材\山海图集.zip"
.\GlassZip.exe --extract "D:\素材\参考.7z"
.\GlassZip.exe --separate "D:\素材\图集.zip" "D:\素材\文档.rar"
.\GlassZip.exe --add "D:\图片" "D:\说明.txt"
```

`--smart` 和 `--smart-delete` 每次处理一个包。后者在解压并校验成功后永久删除原包及对应分卷。失败时返回非零退出码，错误信息可在 `%USERPROFILE%\.glasszip\last-error.txt` 查看。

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

准备 Windows 11 x64、Rust stable MSVC、Visual Studio C++ 构建工具、Windows SDK 和 WebView2。首次构建需要联网获取 `Cargo.lock` 锁定的依赖。

```powershell
cargo build --workspace --release --locked
cargo test --workspace --release --locked
.\target\release\GlassZip.exe
```

生成安装包还需要 Windows SDK 的 `MakeAppx.exe` 和 Inno Setup 6.5 或更高版本。按实际位置调整编译器路径，安装包输出到 `dist\`。

```powershell
.\release.ps1 -InstallerOnly -InnoCompiler "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
```

[版本记录](https://github.com/Evelynn226/GlassZip/releases) · [反馈问题](https://github.com/Evelynn226/GlassZip/issues) · [第三方组件与许可](./THIRD-PARTY-NOTICES.txt)

<sub>展示图取自 GlassZip v0.8.0 实际运行窗口，使用原创背景和示例插画，已移除鼠标指针。实际玻璃效果会随桌面内容和设置变化。</sub>
