# Installs a Windows installer quietly, tries the installed program (check.cjs), and removes it again.
# For a build machine: it leaves nothing behind, and that includes a copy of Prism SEM that was there before.
param([Parameter(Mandatory)] [string] $Installer, [Parameter(Mandatory)] [string] $Tools, [Parameter(Mandatory)] [string] $Out)
$ErrorActionPreference = 'Stop'

function Entry { Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' -ErrorAction SilentlyContinue | Where-Object DisplayName -eq 'Prism SEM' }

$p = Start-Process $Installer -ArgumentList '/S' -Wait -PassThru
if ($p.ExitCode) { throw "The installer ended with $($p.ExitCode)." }
$entry = Entry
if (-not $entry) { throw 'Prism SEM is not in the list of installed programs.' }
if ($entry.Publisher -ne 'Jason Wrench') { throw "The list of installed programs names another publisher: $($entry.Publisher)" }
$folder = $entry.InstallLocation.Trim('"')
$exe = Get-ChildItem $folder -Filter *.exe | Where-Object Name -ne 'uninstall.exe' | Select-Object -First 1
"Installed $($entry.DisplayName) $($entry.DisplayVersion) in $folder"

$shortcut = Get-ChildItem "$env:APPDATA\Microsoft\Windows\Start Menu\Programs" -Recurse -Filter 'Prism SEM.lnk'
if (-not $shortcut) { throw 'There is no Start menu entry.' }
$class = (Get-ItemProperty 'HKCU:\Software\Classes\.psem').'(default)'
$command = (Get-ItemProperty "HKCU:\Software\Classes\$class\shell\open\command").'(default)'
if ($command -notlike "*$($exe.Name)*") { throw "Project files open with: $command" }

New-Item -ItemType Directory -Force $Out | Out-Null
$env:NODE_PATH = "$Tools/node_modules"
node "$PSScriptRoot/check.cjs" $exe.FullName $Out
if ($LASTEXITCODE) { throw 'The installed program did not pass.' }

Start-Process "$folder\uninstall.exe" -ArgumentList '/S' -Wait
# The uninstaller goes on in a copy of itself.
for ($k = 0; $k -lt 30 -and (Test-Path $exe.FullName); $k++) { Start-Sleep 1 }
if ((Test-Path $exe.FullName) -or (Entry)) { throw 'Removing it left the program behind.' }
'Removed again.'
