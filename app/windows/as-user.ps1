# Runs check.ps1 as a person who isn't an administrator, on a build machine whose own account is one. Prism SEM installs for
# one person without administrator rights, and web views started by an administrator refuse a debugging port.
param([Parameter(Mandatory)] [string] $Installer, [Parameter(Mandatory)] [string] $Out)
$ErrorActionPreference = 'Stop'

$user = 'tester'
$password = ConvertTo-SecureString "$([guid]::NewGuid())Aa1!" -AsPlainText -Force
New-LocalUser $user -Password $password | Out-Null
Add-LocalGroupMember -SID 'S-1-5-32-545' -Member $user

$folder = 'C:\try'
New-Item -ItemType Directory -Force "$folder\temp" | Out-Null
Copy-Item $Installer "$folder\setup.exe"
Copy-Item "$PSScriptRoot\check.*" $folder
npm install --prefix $folder --no-audit --no-fund --ignore-scripts playwright-core@1.66.1
if ($LASTEXITCODE) { throw 'playwright-core was not installed.' }
icacls $folder /grant "${user}:(OI)(CI)M" /T /Q | Out-Null

$home2 = "C:\Users\$user"
$run = @{
  FilePath               = (Get-Command pwsh).Source
  ArgumentList           = '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "$folder\check.ps1", '-Installer', "$folder\setup.exe", '-Tools', $folder, '-Out', "$folder\pictures"
  Credential             = [pscredential]::new($user, $password)
  LoadUserProfile        = $true
  WorkingDirectory       = $folder
  Environment            = @{ USERNAME = $user; USERPROFILE = $home2; APPDATA = "$home2\AppData\Roaming"; LOCALAPPDATA = "$home2\AppData\Local"; TEMP = "$folder\temp"; TMP = "$folder\temp" }
  RedirectStandardOutput = "$folder\output.txt"
  RedirectStandardError  = "$folder\errors.txt"
  PassThru               = $true
}
$p = Start-Process @run
$null = $p.Handle # Without it the exit code is lost.
if (-not $p.WaitForExit(600000)) { 'It took more than ten minutes.' }
Get-Content "$folder\output.txt", "$folder\errors.txt"
if (Test-Path "$folder\pictures") { Copy-Item "$folder\pictures" $Out -Recurse }
if (-not $p.HasExited -or $p.ExitCode) { throw 'The installed program did not pass.' }
