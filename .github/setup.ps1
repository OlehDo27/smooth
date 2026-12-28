# Installs a build the way a user does, with rustyfiles, and removes it again. Only for a computer that is thrown away afterwards.
param([Parameter(Mandatory)][string]$Exe)
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'This changes the computer it runs on, so it only runs in CI.' }
function Check($what, $ok) { if ($ok) { "ok: $what" } else { throw "not so: $what" } }
$setup = Join-Path $env:RUNNER_TEMP 'Smooth-Setup.exe'
Copy-Item $Exe $setup
$env:SMOOTH_TEST = '1'
$p = Start-Process $setup '--install --files' -PassThru
Check 'the setup comes to an end' $p.WaitForExit(300000)
Check "it ends well ($($p.ExitCode))" ($p.ExitCode -eq 0)
$smooth = "$env:LOCALAPPDATA\Programs\Smooth\smooth.exe"
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Smooth'
Check 'Smooth is there' (Test-Path $smooth)
Check 'Windows lists it' (Test-Path $key)
Check 'rustyfiles is there' (Test-Path "$env:LOCALAPPDATA\rustyfiles\current\rustyfiles.exe")
Check 'rustyfiles can update itself' (Test-Path "$env:LOCALAPPDATA\rustyfiles\Update.exe")
Check 'rustyfiles has its settings' ((Get-Content "$env:APPDATA\rustyfiles\settings.toml" -Raw) -match 'vertical_tabs = true')
$p = Start-Process $smooth '--uninstall --quiet' -PassThru
Check 'removing comes to an end' $p.WaitForExit(60000)
Start-Sleep 6
Check 'Smooth is gone' (-not (Test-Path $smooth))
Check 'Windows does not list it any more' (-not (Test-Path $key))
