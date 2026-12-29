; The per-user setup program. package.sh compiles it with Inno Setup 6:
;   ISCC /DLabel=.. /DVersion=.. /DStage=<folder of the zip> /O<out> templebash.iss
[Setup]
AppId={{6F1C3B9A-2D4E-4E7B-9C55-7A0E3F8D21B4}
AppName=templebash
AppVersion={#Label}
AppPublisher=templebash contributors
AppPublisherURL=https://github.com/imhasnainizhar/templebash
VersionInfoVersion={#Version}
; No administrator rights: {autopf} is then %LOCALAPPDATA%\Programs.
PrivilegesRequired=lowest
DefaultDirName={autopf}\templebash
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Windows 10 22H2
MinVersion=10.0.19045
ChangesEnvironment=yes
SetupIconFile=..\icon\templebash.ico
UninstallDisplayIcon={app}\templebash.exe
OutputBaseFilename=templebash-{#Label}-windows-x86_64-setup
WizardStyle=modern

[Tasks]
Name: addtopath; Description: "Add templebash to PATH (for your user)"; Flags: unchecked

[Files]
Source: "{#Stage}\templebash.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Stage}\LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Stage}\licenses\*"; DestDir: "{app}\licenses"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{autoprograms}\templebash"; Filename: "{app}\templebash.exe"

[Code]
// The user's PATH is edited by hand: Inno Setup cannot take an entry out again.
const
  EnvironmentKey = 'Environment';

// Where ';<app folder>;' starts in ';<path>;', or 0.
function EntryAt(const Paths: string): Integer;
begin
  Result := Pos(';' + Uppercase(ExpandConstant('{app}')) + ';', ';' + Uppercase(Paths) + ';');
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Paths, Dir: string;
begin
  if (CurStep <> ssPostInstall) or not WizardIsTaskSelected('addtopath') then
    exit;
  if not RegQueryStringValue(HKCU, EnvironmentKey, 'Path', Paths) then
    Paths := '';
  if EntryAt(Paths) > 0 then
    exit;
  Dir := ExpandConstant('{app}');
  // A PATH that ends with ';' keeps doing so.
  if Paths = '' then
    Paths := Dir
  else if Paths[Length(Paths)] = ';' then
    Paths := Paths + Dir + ';'
  else
    Paths := Paths + ';' + Dir;
  RegWriteExpandStringValue(HKCU, EnvironmentKey, 'Path', Paths);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Paths: string;
  At, Count: Integer;
begin
  if (CurUninstallStep <> usPostUninstall) or
    not RegQueryStringValue(HKCU, EnvironmentKey, 'Path', Paths) then
    exit;
  At := EntryAt(Paths);
  if At = 0 then
    exit;
  Count := Length(ExpandConstant('{app}'));
  // Take one ';' with the entry: the one after it, or the one before the last entry.
  if At + Count <= Length(Paths) then
    Count := Count + 1
  else if At > 1 then
  begin
    At := At - 1;
    Count := Count + 1;
  end;
  Delete(Paths, At, Count);
  if Paths = '' then
    RegDeleteValue(HKCU, EnvironmentKey, 'Path')
  else
    RegWriteExpandStringValue(HKCU, EnvironmentKey, 'Path', Paths);
end;
