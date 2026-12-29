#define Version GetVersionNumbersString("..\dist\GlassZip.exe")
#define DisplayVersion GetStringFileInfo("..\dist\GlassZip.exe", "ProductVersion")
[Setup]
AppId={{4E3F06E8-6683-4DAB-A4C4-C9AB2142DEF9}
AppName=GlassZip
AppVersion={#DisplayVersion}
AppVerName=GlassZip {#DisplayVersion}
VersionInfoVersion={#Version}
VersionInfoDescription=GlassZip 安装程序
DefaultDirName={userpf}\GlassZip
DisableDirPage=no
DisableProgramGroupPage=yes
DisableWelcomePage=no
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.22000
SetupIconFile=..\assets\app.ico
UninstallDisplayIcon={app}\GlassZip.exe
OutputDir=..\dist
OutputBaseFilename=GlassZip-{#DisplayVersion}-Setup-x64
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
ChangesAssociations=yes
CloseApplications=yes
RestartApplications=no
AllowNetworkDrive=no
AllowUNCPath=no

[Languages]
Name: "zhcn"; MessagesFile: "ChineseSimplified.isl"

[Messages]
WelcomeLabel1=欢迎安装 GlassZip
WelcomeLabel2=此向导将为当前用户安装 GlassZip {#DisplayVersion}。%n%n下一步可选择安装目录。安装和卸载都会保留你的个人设置。%n%n如果正在使用 GlassZip，请先完成压缩或解压任务并关闭窗口。
SelectDirDesc=选择安装 GlassZip 的位置
SelectDirBrowseLabel=请输入目录，或点击“浏览”选择可写入的本地文件夹。

[Tasks]
Name: "integration"; Description: "注册经典右键菜单、压缩包图标和打开方式"; GroupDescription: "资源管理器集成"
Name: "integration\modern"; Description: "注册 Windows 11 新版右键菜单（需确认管理员提示）"; Flags: unchecked
Name: "desktopicon"; Description: "创建桌面快捷方式"; GroupDescription: "快捷方式"; Flags: unchecked

[Files]
Source: "..\dist\GlassZip.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\glasszip_icons.dll"; DestDir: "{app}"; Flags: ignoreversion; Check: NeedsExtension('glasszip_icons.dll', '{#GetSHA256OfFile("..\dist\glasszip_icons.dll")}')
Source: "..\dist\glasszip_shell.dll"; DestDir: "{app}"; Flags: ignoreversion; Check: NeedsExtension('glasszip_shell.dll', '{#GetSHA256OfFile("..\dist\glasszip_shell.dll")}')
Source: "..\dist\GlassZip.Menu.msix"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\Install-Menu.ps1"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\Install-Menu.cmd"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\Remove-Menu.cmd"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\README.en.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\assets\app.png"; DestDir: "{app}\assets"; Flags: ignoreversion
Source: "..\dist\docs\images\GlassZip-showcase.jpg"; DestDir: "{app}\docs\images"; Flags: ignoreversion
Source: "..\dist\docs\images\appearance.webp"; DestDir: "{app}\docs\images"; Flags: ignoreversion
Source: "..\dist\docs\images\smart.webp"; DestDir: "{app}\docs\images"; Flags: ignoreversion
Source: "..\dist\THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\engine\7z.*"; DestDir: "{app}\engine"; Flags: ignoreversion
Source: "..\dist\engine\*.txt"; DestDir: "{app}\engine"; Flags: ignoreversion
Source: "..\dist\engine\standard\7z.*"; DestDir: "{app}\engine\standard"; Flags: ignoreversion
Source: "..\dist\engine\standard\License.txt"; DestDir: "{app}\engine\standard"; Flags: ignoreversion

[Registry]
; Clean up the former login entry even if Explorer integration is disabled.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "GlassZip"; Flags: deletevalue

[Icons]
Name: "{userprograms}\GlassZip"; Filename: "{app}\GlassZip.exe"; WorkingDir: "{app}"
Name: "{userdesktop}\GlassZip"; Filename: "{app}\GlassZip.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\GlassZip.exe"; Parameters: "--register"; Flags: runhidden waituntilterminated; Tasks: integration
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\Install-Menu.ps1"""; Tasks: integration\modern; Flags: waituntilterminated skipifsilent; AfterInstall: CheckModernMenu
Filename: "{app}\GlassZip.exe"; Description: "启动 GlassZip"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\Install-Menu.ps1"" -UninstallOwned"; Flags: runhidden waituntilterminated; RunOnceId: "GlassZipOwnedMenu"
Filename: "{app}\GlassZip.exe"; Parameters: "--uninstall-owned"; Flags: runhidden waituntilterminated; RunOnceId: "GlassZipOwnedRegistry"

[Code]
// Explorer can keep both extensions loaded during an in-place upgrade.
function NeedsExtension(Name, ExpectedHash: String): Boolean;
var FilePath: String;
begin
  FilePath := ExpandConstant('{app}\') + Name;
  Result := True;
  if FileExists(FilePath) then
    Result := CompareText(GetSHA256OfFile(FilePath), ExpectedHash) <> 0;
end;

procedure CheckModernMenu;
var ResultCode: Integer;
begin
  if not Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
      ExpandConstant('-NoProfile -ExecutionPolicy Bypass -File "{app}\Install-Menu.ps1" -Check'),
      '', SW_HIDE, ewWaitUntilTerminated, ResultCode) or (ResultCode <> 0) then
    MsgBox('Windows 11 新版菜单未注册到此目录。若已在其他位置注册，请先从原目录移除菜单，再运行新目录的 Install-Menu.cmd。', mbInformation, MB_OK);
end;
