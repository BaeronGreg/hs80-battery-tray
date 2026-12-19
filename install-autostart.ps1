# Adds HS80BatteryTray.exe (from this folder) to Windows startup and starts it.
# Remove from startup:  powershell -ExecutionPolicy Bypass -File install-autostart.ps1 -Uninstall
param([switch]$Uninstall)

$exe = Join-Path $PSScriptRoot 'HS80BatteryTray.exe'
$lnk = Join-Path ([Environment]::GetFolderPath('Startup')) 'HS80 Battery Tray.lnk'

Get-Process HS80BatteryTray -ErrorAction SilentlyContinue | Stop-Process -Force

if ($Uninstall) {
    Remove-Item $lnk -ErrorAction SilentlyContinue
    Write-Host 'Removed from startup.'
    return
}

$s = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk)
$s.TargetPath = $exe
$s.Arguments = ''
$s.WorkingDirectory = $PSScriptRoot
$s.Description = 'Corsair HS80 battery level in the tray'
$s.IconLocation = "$exe,0"
$s.Save()

Start-Process $exe
Write-Host "Autostart: $lnk -> $exe"
