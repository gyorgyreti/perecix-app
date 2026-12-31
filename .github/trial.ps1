# Only for the CI's throwaway machine: installs and removes real programs.
param([string]$what, [string]$setup)
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true" -and -not ($env:PERECIX_GUEST -eq "1" -and (Test-Path -LiteralPath 'C:\ProgramData\perecix-disposable' -PathType Leaf))) { throw "Requires a disposable desktop" }
function Fail($m) { echo "::error title=Trial::$m"; exit 1 }
New-Item -ItemType Directory -Force pictures | Out-Null
function Picture($name) {
  Add-Type -AssemblyName System.Windows.Forms, System.Drawing
  $b = [Windows.Forms.Screen]::PrimaryScreen.Bounds
  $i = New-Object Drawing.Bitmap $b.Width, $b.Height
  [Drawing.Graphics]::FromImage($i).CopyFromScreen($b.Location, [Drawing.Point]::Empty, $b.Size)
  $i.Save((Join-Path $PWD "pictures\$name.png"))
}
$uninstall = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall"
function Version($name) { (Get-ItemProperty "$uninstall\$name" -ErrorAction SilentlyContinue).DisplayVersion }

$hub = if ($env:HUB) { $env:HUB } else { "target\debug\examples\hub.exe" }  # made by build-here-windows.sh, if it comes from there
function Hub { & $hub @args; if ($LASTEXITCODE) { Fail "hub $args" } }

if ($what -in "notes", "capture") {
  $name = @{ notes = "Notes"; capture = "Capture" }[$what]
  if (-not $env:HUB) { cargo build -q -p hub-core --example hub }
  Hub install $what
  $v = Version "Perecix $name"
  if (-not $v) { Fail "$name is not installed" }
  Hub launch $what
  Start-Sleep 10
  if (-not (Get-Process "perecix-$what" -ErrorAction SilentlyContinue)) { Fail "$name does not run" }
  Picture $what
  Hub uninstall $what
  if (Version "Perecix $name") { Fail "$name is still installed" }
  if (Test-Path "$env:LOCALAPPDATA\Perecix $name\perecix-$what.exe") { Fail "the program of $name stayed" }
  echo "::notice title=$name (Windows)::$v installed, started, removed"
} elseif ($what -eq "scripts") {
  # It works as administrator, so it is installed for the whole computer.
  if (-not $env:HUB) { cargo build -q -p hub-core --example hub }
  $uninstall = $uninstall -replace "^HKCU", "HKLM"
  $exe = "$env:ProgramFiles\Perecix Scripts\perecix-scripts.exe"
  Hub install scripts
  $v = Version "Perecix Scripts"
  if (-not $v -or -not (Test-Path $exe)) { Fail "Scripts is not installed" }
  Hub launch scripts
  Start-Sleep 10
  $before = Get-Process perecix-scripts -ErrorAction SilentlyContinue
  if (-not $before) { Fail "Scripts does not run" }
  Picture scripts
  Hub install scripts  # over the running one, as an update
  Start-Sleep 5
  $after = Get-Process perecix-scripts -ErrorAction SilentlyContinue
  if (-not $after -or $after.Id -contains $before.Id) { Fail "Scripts was not started again after an update" }
  Hub uninstall scripts
  if (Version "Perecix Scripts") { Fail "Scripts is still installed" }
  if (Test-Path $exe) { Fail "the program of Scripts stayed" }
  echo "::notice title=Scripts (Windows)::$v installed, started, updated while running, removed"
} elseif ($what -eq "safe") {
  if (-not $env:HUB) { cargo build -q -p hub-core --example hub }
  Hub status
  $old = Join-Path $env:RUNNER_TEMP "old.exe"
  Invoke-WebRequest https://github.com/gyorgyreti/perecix-safe/releases/download/v0.7.0/Perecix.Safe_0.7.0_x64-setup.exe -OutFile $old
  Start-Process $old -ArgumentList "/S" -Wait
  if ((Version "Perecix Safe") -ne "0.7.0") { Fail "the old Safe is not there" }
  Hub launch safe
  Start-Sleep 8
  $before = Get-Process george-safe
  Hub install safe
  $v = Version "Perecix Safe"
  if (-not $v -or [version]$v -le [version]"0.7.0") { Fail "not updated: $v" }
  Start-Sleep 5
  $after = Get-Process george-safe -ErrorAction SilentlyContinue
  if (-not $after) { Fail "Safe was running, but it was not started again" }
  if ($after.Id -contains $before.Id) { Fail "the old Safe still runs" }
  Hub uninstall safe
  if (Version "Perecix Safe") { Fail "still installed" }
  if (Test-Path "$env:LOCALAPPDATA\Perecix Safe\george-safe.exe") { Fail "the program stayed" }
  if (-not (Test-Path "$env:APPDATA\George Safe")) { Fail "the user's data is gone" }
  Hub install safe
  if ((Version "Perecix Safe") -ne $v) { Fail "not installed afresh" }
  if (-not (Get-ChildItem "$env:APPDATA\Microsoft\Windows\Start Menu\Programs" -Recurse -Filter "Perecix Safe.lnk")) { Fail "no Start menu entry" }
  echo "::notice title=Safe (Windows)::updated from 0.7.0 to $v while running, removed, installed afresh"
} else {
  if (-not $setup) { $setup = "target\release\bundle\nsis\*-setup.exe" }
  $setup = (Get-Item $setup)[0].FullName
  Start-Process $setup -ArgumentList "/S" -Wait
  $exe = "$env:LOCALAPPDATA\Perecix\perecix.exe"
  if (-not (Test-Path $exe)) { Fail "no $exe" }
  $p = Start-Process $exe -PassThru
  # a slow machine takes its time with the first window
  $t = Get-Date
  do { Start-Sleep 1; $p.Refresh() } until ($p.HasExited -or $p.MainWindowTitle -eq "Perecix" -or ((Get-Date) - $t).TotalSeconds -gt 60)
  if ($p.HasExited) { Fail "it stopped: $($p.ExitCode)" }
  if ($p.MainWindowTitle -ne "Perecix") { Picture "perecix-no-window"; Fail "no window" }
  Start-Sleep 3
  Picture "perecix"
  $second = Start-Process $exe -PassThru
  if (-not $second.WaitForExit(10000)) { Fail "a second copy runs" }
  # What its own update does: the installer runs beside the open program, then the new one starts.
  Start-Process $setup -ArgumentList "/P", "/R", "/UPDATE"
  $t = Get-Date
  do { Start-Sleep 1; $new = Get-Process perecix -ErrorAction SilentlyContinue | Where-Object Id -ne $p.Id }
  until ($new -or ((Get-Date) - $t).TotalSeconds -gt 60)
  if (-not $new) { Fail "not started again after its own update" }
  Start-Sleep 6
  Picture "perecix-after-update"
  echo "::notice title=Perecix (Windows)::installed, its window opens, one copy runs, and it starts again after an update"
}
exit 0
