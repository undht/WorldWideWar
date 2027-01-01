# Windows hosted runner only. Send input to our own test window and save
# snapshots of the client area on the disposable VM.
$ErrorActionPreference = 'Stop'
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted') { throw 'Requires a hosted runner' }
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
public class Client {
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint msg, int key, int pos);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref System.Drawing.Point p);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out System.Drawing.Rectangle r);
}
'@ -ReferencedAssemblies System.Drawing.Primitives

$outDir = (New-Item -ItemType Directory -Path target/playtest -Force).FullName
$save = Join-Path $outDir 'www-kestrel-v1.json'
function Invoke-Click([int]$x, [int]$y = 470) {
    $pos = $x + ($y -shl 16)
    foreach ($eventId in 0x200, 0x201, 0x202) {
        if (![Client]::PostMessage($window, $eventId, [int]($eventId -eq 0x201), $pos)) {
            throw 'Click failed'
        }
    }
    Start-Sleep -Milliseconds 150
}
function Read-Campaign {
    $before = (Get-Item $save -ErrorAction SilentlyContinue).LastWriteTimeUtc
    Invoke-Click 635
    for ($i = 0; $i -lt 50; $i++) {
        $current = Get-Item $save -ErrorAction SilentlyContinue
        if ($current.Length -gt 0 -and $current.LastWriteTimeUtc -ne $before) {
            return Get-Content -Raw $save | ConvertFrom-Json
        }
        Start-Sleep -Milliseconds 100
    }
    throw 'Save did not update'
}
function Save-View([string]$name) {
    $point = [Drawing.Point]::Empty
    $rect = [Drawing.Rectangle]::Empty
    if (![Client]::ClientToScreen($window, [ref]$point) -or
        ![Client]::GetClientRect($window, [ref]$rect)) { throw 'Missing window' }
    Write-Host "$name client area $rect"
    $bitmap = [Drawing.Bitmap]::new($rect.Width, $rect.Height)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    try {
        $graphics.CopyFromScreen($point, [Drawing.Point]::Empty, $rect.Size)
        $bitmap.Save((Join-Path $outDir "$name.png"), [Drawing.Imaging.ImageFormat]::Png)
    } finally { $graphics.Dispose(); $bitmap.Dispose() }
}

Write-Host ([Environment]::OSVersion) ([Windows.Forms.Screen]::PrimaryScreen.Bounds)
$game = Start-Process ./mesa/x64/desktop.exe -PassThru -Environment @{
    USERPROFILE = $outDir
    GALLIUM_DRIVER = 'llvmpipe'
}
try {
    for ($n = 0; $n -lt 100; $n++) {
        $game.Refresh()
        if ($game.HasExited) { throw "Early exit $($game.ExitCode)" }
        if ($game.MainWindowTitle -like '*Kestrel Crossing*') { break }
        Start-Sleep -Milliseconds 200
    }
    $window = $game.MainWindowHandle
    if (!$window.ToInt64()) { throw 'No Kestrel window' }
    Start-Sleep -Seconds 2
    Save-View 'start'
    Invoke-Click 170 # Play
    Start-Sleep -Milliseconds 1200
    Invoke-Click 70 # Pause
    $paused = Read-Campaign
    Start-Sleep -Milliseconds 1200
    if ($paused.hour -lt 1 -or (Read-Campaign).hour -ne $paused.hour) { throw 'Pause failed' }
    Invoke-Click 285 # Fast
    Start-Sleep -Milliseconds 1150
    Invoke-Click 70
    $rail = Read-Campaign
    if ($rail.hour -lt 7 -or $rail.log[5][0] -ne 0 -or $rail.log[6][0] -ne 4) {
        throw 'Rail arrival differs from H6'
    }
    Save-View 'rail'
    Invoke-Click 90 255 # Valley road
    Invoke-Click 285
    for ($i = 0; $i -lt 40; $i++) {
        if ((Read-Campaign).hour -ge 23) { break }
    }
    Invoke-Click 70
    $mid = Read-Campaign
    if ($mid.hour -lt 22 -or $mid.hour -ge 30) { throw 'Missed closure' }
    $arrival = $rail.hour + 4
    if ($mid.eta[0] -ne $arrival -or $mid.log[($arrival-1)][0] -ne 0 -or $mid.log[$arrival][0] -ne 5) {
        throw 'Incorrect reroute arrival'
    }
    Write-Host "Pause H$($paused.hour), switch H$($rail.hour), arrival H$arrival, save H$($mid.hour)"
    $snapshot = Get-Content -Raw $save
    Invoke-Click 510 # Restart
    Save-View 'restart'
    if ((Read-Campaign).hour -ne 0) { throw 'Restart failed' }
    [IO.File]::WriteAllText($save, $snapshot)
    Invoke-Click 765 # Load
    Start-Sleep -Milliseconds 1200
    Save-View 'restored'
    $null = Read-Campaign
    if ((Get-Content -Raw $save) -cne $snapshot) { throw 'Reload differs from paused save' }
} finally {
    if (!$game.HasExited) { $game.Kill() }
}
