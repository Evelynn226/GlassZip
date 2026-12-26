<p align="center">
  <img src="assets/app.png" width="84" alt="">
</p>
<h1 align="center">GlassZip</h1>
<p align="center">
  A Windows 11 archive manager written in Rust. Featuring a customizable, real-time glass rendering interface.<br>Supports common formats such as ZIP, 7Z, and RAR, as well as ZSTD compression. Includes intelligent extraction and file preview, while remaining lightweight and visually appealing.
</p>
<p align="center">
  <a href="./README.md">简体中文</a> · <strong>English</strong>
</p>
<p align="center">
  <a href="https://github.com/Evelynn226/GlassZip/releases/tag/0.8.0"><strong>Download v0.8.0</strong></a> ·
  <a href="#smart-extract">Smart Extract</a> ·
  <a href="#supported-formats">Formats</a> ·
  <a href="#glass-effects">Glass effects</a> ·
  <a href="#keyboard-shortcuts">Shortcuts</a> ·
  <a href="#build-from-source">Build</a>
</p>

<p align="center">
  <img src="docs/images/GlassZip-showcase.jpg" width="100%" alt="GlassZip in dark mode showing two folders, four landscape illustrations and two nested archives in a ZIP file">
</p>

Say you only want the purple moonlit landscape in the screenshot. Open `山海图集.zip`, select the thumbnail labeled **03 月夜.jpg**, and press **Space** for a larger view. Press Space again to return to the grid, then drag the image to your desktop. If the image is inside another ZIP, double-click that ZIP to look inside.

## Why GlassZip

When someone sends you a collection of photos or design files, you often need to see what's inside before deciding what to keep. Extracting everything to find one image quickly fills your Downloads folder with temporary copies.

GlassZip lets you browse images, read documents and search for files in one window. When you do want the whole archive, you can extract it from File Explorer. Closing the window exits the app. GlassZip doesn't run at sign-in or stay in the system tray.

## Installation

1. On **Windows 11 x64**, run [GlassZip-0.8.0-Setup-x64.exe](https://github.com/Evelynn226/GlassZip/releases/download/0.8.0/GlassZip-0.8.0-Setup-x64.exe) and choose an installation folder. GlassZip includes its compression engines. The interface requires the [WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/).
2. Choose the classic context menu, the Windows 11 menu, or both. The Windows 11 extension is an unsigned local package. Windows asks for administrator approval to register it.
3. To open archives by double-clicking, go to **Settings → System integration → Set default apps** (设置 → 系统集成 → 设置默认应用) and select GlassZip for the file types you want.

The v0.8.0 interface is in Simplified Chinese. This guide includes the Chinese labels for key commands.

<details>
<summary>Register or remove the context menu after installation</summary>

Run `Install-Menu.cmd` from the installation folder to register the menu. Run `Remove-Menu.cmd` to remove the menu and related integrations. If the menu still points to an older copy of GlassZip, remove the registration from the old folder before registering the new one.

</details>

## Browsing and previews

- **Find a photo by sight.** In Grid view, hold `Ctrl` and scroll to resize thumbnails. Switch to List view to compare file sizes, compression methods and modification dates. Under Default view (默认视图), choose List, Grid or the last view you used.
- **Search the current folder.** Type part of a filename to search the folder and its subfolders. Select a file and press Space to preview it. Use `←` and `→` to move between supported files.
- **Drag out several items at once.** Start dragging on empty space to draw a selection box. Drag to the edge to keep scrolling. Drop the selected files or folders into File Explorer to copy them without changing the archive.

### Archives inside archives

**Explore one layer at a time.** Double-click a nested archive or select it and press `Enter`. Click **Parent archive** (外层压缩包) to return to the previous folder and search results. Smart Extract saves files from a nested archive next to the outermost archive.

**Extract all layers.** Clear the selection, click the arrow next to **Smart Extract** and choose **Extract nested archives to…** (多级解压到…). GlassZip creates a separate folder at the destination and keeps the original archive and all nested archives. If the layers use different passwords, open them individually and enter each password when prompted.

<details>
<summary>Limits for nested archives and previews</summary>

| Operation | Limit |
| --- | --- |
| Browse nested archives | Up to 8 nested levels. Each inner archive, including all its parts, can be up to 8 GiB |
| Extract all layers | Up to 8 levels including the outer archive, 128 archives, 100,000 entries and 16 GiB in total based on the sizes reported by the archives |
| Preview files | 2 MiB for plain text and 64 MiB for images, DOCX and ODT |

GlassZip extracts the selected inner archive to a temporary folder and removes it when you return to the parent or close the window. Allow enough free disk space for the extracted files.

</details>

## Smart Extract

Right-click `山海图集.zip` in File Explorer and choose **Smart Extract** (智能解压). If the archive contains a single top-level file or folder, GlassZip places it beside the archive. If it contains several items, GlassZip groups them in a folder named `山海图集`. When a name is already in use, GlassZip adds a number to keep the existing item intact.

<p align="center">
  <img src="docs/images/smart.webp" width="560" alt="Compact Smart Extract window showing the archive name, a progress bar at 26% and the Cancel button">
</p>

Starting Smart Extract from File Explorer opens a small progress window. Press `Esc` or click **Cancel** (取消) to stop the job. The window closes automatically on success.

| File Explorer command | What it does |
| --- | --- |
| Smart Extract (智能解压) | Extracts beside the archive and creates a folder when needed |
| Extract to… (解压到…) | Lets you choose the destination |
| Extract separately to… (分别解压到…) | Applies Smart Extract to each selected archive in a destination you choose once |
| Add to archive… (添加到压缩包…) | Creates an archive from selected files and folders with your choice of format, compression level and password |
| Smart Extract and Delete (智能解压并删除) | Permanently deletes the original archive and its volumes after successful extraction and verification |

> [!WARNING]
> Smart Extract and Delete bypasses the Recycle Bin. Choose Smart Extract to keep the original archive.

## Supported formats

| Operation | Formats and methods |
| --- | --- |
| Browse and extract | ZIP, 7Z, RAR, TAR, GZ, BZ2, XZ, ZST |
| Create archives | ZIP with Deflate or Zstandard, 7Z with LZMA2 or Zstandard |
| Extract split archives | Common sets such as `.part01.rar`, `.7z.001` and `.zip.001`. Keep all parts together in one folder |
| Preview images | JPEG, PNG, WebP, GIF, BMP, ICO |
| Preview text | TXT, Markdown, CSV, JSON, source code and other text files, plus plain text from DOCX and ODT documents |

**For sharing files**, ZIP with Deflate offers broad compatibility. If you use Zstandard, check that the recipient's extraction tool supports it. GlassZip can browse and extract RAR files but cannot create them.

Open **Settings → Component updates** (设置 → 组件更新) to check for stable releases. Both standalone archive engines can be updated in the app. The ZIP library and its Zstandard component ship with GlassZip updates.

## Password manager

Open **Settings → Password manager** (设置 → 密码管理器) to add, edit or delete saved passwords. You can pick one when creating or extracting an archive. Select **Remember password** (记住密码) to save it after the operation succeeds. The next time a password prompt appears for the same path, GlassZip can fill it in automatically. You still confirm before use.

> [!NOTE]
> GlassZip stores the vault locally at `%USERPROFILE%\.glasszip\passwords.dat` and encrypts it with Windows DPAPI for the current user. It never uploads the vault. Other programs running under the same account may be able to decrypt it. Keep a separate backup of important passwords in case you switch accounts or reinstall Windows.

## Glass effects

Choose Light, Dark or System in **Settings** (设置). As you move the window, the glass reflects the colors of the desktop behind it. You can adjust the font and text size even with glass effects turned off.

<p align="center">
  <img src="docs/images/appearance.webp" width="100%" alt="GlassZip in light mode with sliders for the glass effect, font and size controls, and the default view selector">
</p>

| Desired effect | Settings to try |
| --- | --- |
| Show more wallpaper color | Lower background opacity (底色浓度) and raise saturation (饱和度) slightly |
| Reduce distracting text behind the window | Increase frost (磨砂度) and background opacity |
| Make the edges bend light more visibly | Increase refraction (折射度), then adjust tint strength (染色强度) and hue (色调) |
| Match the opening screenshot | Dark mode, 35% frost, 75% refraction, 74% saturation, 37% tint strength, 214° hue and 37% background opacity |

[rf-glass](https://github.com/gelenmedya/rustyfiles/tree/b4c8f759d0224470543a39e00e73caa3fb33f45c/crates/rf-glass) renders the glass locally. On some systems, the window may be missing from screenshots or screen recordings. Temporarily turn off glass effects if this happens. GlassZip uses a solid background when desktop capture is unavailable.

## Keyboard shortcuts

| Action | Shortcut |
| --- | --- |
| Open / create an archive | `Ctrl + O` / `Ctrl + N` |
| Open a folder or nested archive, or preview a file | `Enter` |
| Open or close a preview | `Space` |
| Preview the previous / next file | `←` / `→` |
| Go back / forward | `Alt + ←` / `Alt + →` |
| Go up one folder or return to the parent archive from the inner root | `Backspace` |
| Select all / toggle an item / select a range | `Ctrl + A` / `Ctrl + click` / `Shift + click` |

<details>
<summary>Command line and custom file manager actions</summary>

Open PowerShell in the installation folder and replace the sample paths with your own.

```powershell
.\GlassZip.exe --smart "D:\Assets\Landscapes.zip"
.\GlassZip.exe --extract "D:\Assets\References.7z"
.\GlassZip.exe --separate "D:\Assets\Photos.zip" "D:\Assets\Documents.rar"
.\GlassZip.exe --add "D:\Images" "D:\Notes.txt"
```

`--smart` and `--smart-delete` accept one archive at a time. The latter permanently deletes the original archive and its volumes after successful extraction and verification. Failures return a nonzero exit code. Check `%USERPROFILE%\.glasszip\last-error.txt` for details.

</details>

## Related projects

[GlassImage](https://github.com/Evelynn226/GlassImage) for photos · [GlassReader](https://github.com/Evelynn226/GlassReader) for documents · [GlassNote](https://github.com/Evelynn226/GlassNote) for text editing · [GlassClip](https://github.com/Evelynn226/GlassClip) for clipboard history · [GlassPulse](https://github.com/Evelynn226/GlassPulse) for performance monitoring

## Build from source

Use Windows 11 x64, stable Rust with the MSVC toolchain, Visual Studio C++ Build Tools, the Windows SDK and WebView2. The first build needs an internet connection to fetch the dependencies pinned in `Cargo.lock`.

```powershell
cargo build --workspace --release --locked
cargo test --workspace --release --locked
.\target\release\GlassZip.exe
```

Building the installer also requires `MakeAppx.exe` from the Windows SDK and Inno Setup 6.5 or later. Adjust the compiler path as needed. The installer is written to `dist\`.

```powershell
.\release.ps1 -InstallerOnly -InnoCompiler "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
```

[Releases](https://github.com/Evelynn226/GlassZip/releases) · [Report an issue](https://github.com/Evelynn226/GlassZip/issues) · [Third-party notices](./THIRD-PARTY-NOTICES.txt)

<sub>These high-resolution previews use the GlassZip v0.8.0 interface and the rf-glass offscreen renderer, with original backgrounds and sample illustrations. The glass effect varies with your desktop and settings.</sub>
