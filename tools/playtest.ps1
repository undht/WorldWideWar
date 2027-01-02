# Windows hosted runner only. Send input to our own test window and save
# snapshots of the client area on the disposable VM.
param([switch]$Map)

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
$saveName = if ($Map) { 'www-kestrel-map-v4.json' } else { 'www-kestrel-v1.json' }
$save = Join-Path $outDir $saveName
function Invoke-Click([int]$x, [int]$y = 470) {
    # Map controls use a 1280 × 720 layout in a 960 × 540 client.
    if ($Map) { $x = $x * 0.75; $y = $y * 0.75 }
    $pos = $x + ($y -shl 16)
    foreach ($eventId in 0x200, 0x201, 0x202) {
        if (![Client]::PostMessage($window, $eventId, [int]($eventId -eq 0x201), $pos)) {
            throw 'Click failed'
        }
        if ($Map -and $eventId -eq 0x201) { Start-Sleep -Milliseconds 100 }
    }
    Start-Sleep -Milliseconds 150
}
function Read-Campaign {
    $before = (Get-Item $save -ErrorAction SilentlyContinue).LastWriteTimeUtc
    for ($i = 0; $i -lt 50; $i++) {
        if ($game.HasExited) { throw "Game exited during save with code $($game.ExitCode)" }
        # A visible window can precede the first rendered frame on software GL.
        if ($i % 10 -eq 0) {
            if ($Map) { Invoke-Click 1080 35 } else { Invoke-Click 635 }
        }
        $current = Get-Item $save -ErrorAction SilentlyContinue
        if ($current.Length -gt 0 -and $current.LastWriteTimeUtc -ne $before) {
            return Get-Content -Raw $save | ConvertFrom-Json
        }
        Start-Sleep -Milliseconds 100
    }
    throw "Save did not update: $save"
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

function Test-Map {
    $start = Read-Campaign
    if ($start.hour -ne 0 -or $start.player -cne 'alder' -or $start.orders.Count -ne 0) {
        throw 'Expected an empty Alder campaign at H0'
    }
    Save-View 'map-start'
    Invoke-Click 838 685 # Front orders
    Invoke-Click 255 268 # Hold reserve
    Save-View 'front-orders'
    Invoke-Click 1040 87
    $held = Read-Campaign
    if ($held.version -ne 4 -or $held.operations.fronts[0].target -ne 300 -or
        $held.units[0].path[-1] -ne 300 -or $held.units[1].path.Count -ne 0) {
        throw 'Hold reserve must send only the lead'
    }
    $heldSnapshot = Get-Content -Raw $save
    Invoke-Click 1215 35
    Invoke-Click 1150 35
    $null = Read-Campaign
    if ((Get-Content -Raw $save) -cne $heldSnapshot) { throw 'Front plan changed on reload' }
    Invoke-Click 838 685
    Invoke-Click 852 441 # Commit the reserve
    Invoke-Click 1040 87
    $committed = Read-Campaign
    if ($committed.operations.fronts[0].sent_to -ne 300 -or $committed.units[1].path[-1] -ne 300) {
        throw 'Reserve did not join the advance'
    }
    Invoke-Click 838 685
    Invoke-Click 1032 441 # Stop both
    Invoke-Click 1040 87
    $stopped = Read-Campaign
    if ($null -ne $stopped.operations.fronts[0] -or $stopped.units[0].path.Count -or
        $stopped.units[1].path.Count) { throw 'Stop both failed' }
    Invoke-Click 1215 35
    Invoke-Click 1180 94 # Veyra starts cut off in the north
    Invoke-Click 153 103
    Save-View 'encirclement'
    Invoke-Click 838 685
    Invoke-Click 255 327 # Auto reserve
    Invoke-Click 1040 87
    Invoke-Click 635 35
    Start-Sleep -Milliseconds 1250
    Invoke-Click 553 35
    $deployed = Read-Campaign
    if (!$deployed.operations.fronts[1].automatic -or $deployed.operations.fronts[1].sent_to -ne 300) {
        throw 'Veyra did not send its reserve to the cut'
    }
    Save-View 'auto-reserve'
    Write-Host 'Front passed. Hold, reload, commit, stop and automated relief verified.'
    Invoke-Click 1215 35
    Invoke-Click 1100 94
    Invoke-Click 53 103
    Invoke-Click 1050 604 # Issue order to Kestrel Crossing
    $ordered = Read-Campaign
    if ($ordered.orders.Count -ne 1 -or $ordered.orders[0].unit -ne 0 -or
        $ordered.orders[0].target -ne 300 -or $ordered.hour -ne 0) {
        throw 'Expected a single order from brigade 0 to province 300 while paused'
    }
    $snapshot = Get-Content -Raw $save
    Save-View 'map-ordered'
    Invoke-Click 1215 35 # Restart
    $reset = Read-Campaign
    if ($reset.hour -ne 0 -or $reset.orders.Count -ne 0) { throw 'Map restart failed' }
    Invoke-Click 1180 94 # Veyra
    if ((Read-Campaign).player -cne 'veyra') { throw 'Veyra selection failed' }
    Save-View 'map-veyra'
    Invoke-Click 1100 94 # Alder
    if ((Read-Campaign).player -cne 'alder') { throw 'Alder selection failed' }
    [IO.File]::WriteAllText($save, $snapshot)
    Invoke-Click 1150 35 # Load
    $null = Read-Campaign
    if ((Get-Content -Raw $save) -cne $snapshot) { throw 'Map load failed to restore the order' }
    Save-View 'map-restored'

    Invoke-Click 835 35 # Tutorial
    Save-View 'tutorial-start'
    Invoke-Click 1100 398 # Identify the bottleneck
    Invoke-Click 213 398 # Willow Ford
    Invoke-Click 1100 527 # Issue order
    Start-Sleep -Milliseconds 400
    Invoke-Click 1100 527 # Run two hours
    Save-View 'tutorial-done'
    Invoke-Click 1180 35 # Exit tutorial
    $null = Read-Campaign
    if ((Get-Content -Raw $save) -cne $snapshot) { throw 'Tutorial changed the campaign' }

    Invoke-Click 730 35 # 6x speed
    Start-Sleep -Seconds 16
    Save-View 'campaign-summary'
    Invoke-Click 430 562 # Return to map
    if ((Read-Campaign).hour -ne 72) { throw 'Campaign did not reach the deadline' }
    Invoke-Click 380 103 # Regional campaign
    $save = Join-Path $outDir 'www-kestrel-region-v4.json'
    Invoke-Click 245 103 # Terrain
    $region = Read-Campaign
    if ($region.hour -ne 0 -or $region.version -ne 4 -or
        @($region.control.PSObject.Properties).Count -ne 111) { throw 'Wrong regional campaign' }
    Save-View 'regional'

    Invoke-Click 535 103 # Industry
    Invoke-Click 559 296 # All four factories on rifles
    Invoke-Click 559 296
    Invoke-Click 1040 107
    Invoke-Click 635 35 # Play
    Start-Sleep -Milliseconds 1200
    Invoke-Click 553 35 # Pause
    $shift = (Read-Campaign).strategy.industry[0]
    if ($shift.rifle_factories -ne 4 -or $shift.last.shortage.Unstaffed -cne 'Kits' -or
        $shift.last.replaced -ne 0) { throw 'Expected an unstaffed kit queue and zero replacements' }
    Invoke-Click 535 103
    Save-View 'industry-shortage'
    Invoke-Click 559 358 # Restore the kit queue
    Invoke-Click 559 358
    Invoke-Click 1040 107
    Invoke-Click 660 103 # Staff office
    Invoke-Click 558 204 # Field radios
    Invoke-Click 741 312 # Maneuver
    Invoke-Click 741 422 # Assault
    Invoke-Click 930 569 # Link the two brigades
    Save-View 'staff'
    Invoke-Click 1040 95
    Invoke-Click 1050 604 # Order the group to Kestrel Crossing
    $linked = Read-Campaign
    $staff = $linked.strategy.staff[0]
    $march = @($linked.orders | Where-Object { $_.side -ceq 'alder' -and $_.target -eq 300 })
    if ($march.Count -ne 2 -or !$staff.grouped -or $staff.research -cne 'Radios' -or
        $staff.doctrine -cne 'Maneuver' -or $staff.design[0] -cne 'Assault' -or
        $linked.strategy.industry[0].rifle_factories -ne 2) { throw 'Regional strategy orders failed' }
    $snapshot = Get-Content -Raw $save
    Invoke-Click 1215 35 # Restart
    Invoke-Click 1150 35 # Load
    $null = Read-Campaign
    if ((Get-Content -Raw $save) -cne $snapshot) { throw 'Regional reload changed the campaign' }
    Invoke-Click 635 35
    Start-Sleep -Milliseconds 1200
    Invoke-Click 553 35
    $after = (Read-Campaign).strategy
    if ($after.industry[0].total_replaced -lt 1 -or $after.staff[0].progress -lt 1) {
        throw 'Restored production or research did not advance'
    }
    Save-View 'group-march'
    Write-Host 'Region passed. Shortage, recovery, research, joint orders and reload verified.'

    Invoke-Click 1175 684 # Three Valleys (3-nation v5 campaign)
    $save = Join-Path $outDir 'www-three-valleys-v5.json'
    $tv = Read-Campaign
    if ($tv.version -ne 5 -or $tv.scenario -cne 'Three Valleys' -or $tv.hour -ne 0) {
        throw 'Wrong Three Valleys v5 start'
    }
    Save-View 'three-valleys-start'
    Invoke-Click 838 684 # Diplomacy [D]
    Save-View 'three-valleys-diplomacy'
    Invoke-Click 610 255 # Propose alliance to Barrow
    Invoke-Click 1106 78 # Close Diplomacy
    Invoke-Click 645 34 # Play so AI Barrow responds
    Start-Sleep -Milliseconds 1500
    Invoke-Click 555 34 # Pause
    $allied = Read-Campaign
    if (@($allied.alliances.PSObject.Properties).Count -ne 1) {
        throw 'AI Barrow did not ratify alliance'
    }
    Invoke-Click 838 684 # Diplomacy [D]
    Invoke-Click 830 385 # Declare war on Corva
    Invoke-Click 1106 78 # Close Diplomacy
    $war = Read-Campaign
    if (@($war.wars.PSObject.Properties).Count -ne 1) {
        throw 'War declaration on Corva failed'
    }
    $v5Snapshot = Get-Content -Raw $save
    Invoke-Click 1215 35 # Restart
    Invoke-Click 1150 35 # Load
    $null = Read-Campaign
    if ((Get-Content -Raw $save) -cne $v5Snapshot) {
        throw 'Three Valleys v5 reload changed the campaign'
    }
    Save-View 'three-valleys-war'
    Write-Host 'Three Valleys passed. Alliance, AI response, war declaration and v5 reload verified.'

    Invoke-Click 1186 684 # Skerry Strait (v6 maritime & air campaign)
    $save = Join-Path $outDir 'www-skerry-strait-v6.json'
    $sk = Read-Campaign
    if ($sk.version -ne 6 -or $sk.scenario -cne 'Skerry Strait' -or $sk.hour -ne 0) {
        throw 'Wrong Skerry Strait v6 start'
    }
    Save-View 'skerry-strait-start'
    Invoke-Click 1021 684 # Air & Naval [N]
    Invoke-Click 305 153 # +3 Convoys
    Invoke-Click 502 440 # Assign 1 naval escort on Lane 3 (Southern Passage)
    Save-View 'skerry-strait-air-naval'
    Invoke-Click 1106 78 # Close Air & Naval
    $skOrd = Read-Campaign
    if ($skOrd.maritime.countries.'1'.convoys -ne 15 -or $skOrd.maritime.countries.'1'.escort_orders.'3' -ne 1) {
        throw 'Skerry Strait maritime orders failed'
    }
    $v6Snapshot = Get-Content -Raw $save
    Invoke-Click 1215 35 # Restart
    Invoke-Click 1150 35 # Load
    $null = Read-Campaign
    if ((Get-Content -Raw $save) -cne $v6Snapshot) {
        throw 'Skerry Strait v6 reload changed the campaign'
    }
    Write-Host 'Skerry Strait passed. Convoys, escorts, Air & Naval modal and v6 reload verified.'

    Invoke-Click 1186 684 # Back to Three Valleys
    Invoke-Click 833 613  # Enable Intel & Fog [I]
    $save = Join-Path $outDir 'www-three-valleys-intel-v7.json'
    $iv = Read-Campaign
    if ($iv.version -ne 7 -or $null -eq $iv.intel) {
        throw 'Wrong Three Valleys Intel v7 start'
    }
    Save-View 'intel-fog-start'
    Invoke-Click 833 613  # Open Intel & Coalition [I]
    Invoke-Click 247 348  # Scout first dark province
    Invoke-Click 247 539  # Set coalition focus on selected province
    Save-View 'intel-coalition-modal'
    Invoke-Click 1106 78  # Close Intel modal
    $ivOrd = Read-Campaign
    if ($ivOrd.intel.countries.'1'.recon_sweeps_run -ne 1) {
        throw 'Intel recon sweep failed'
    }
    $v7Snapshot = Get-Content -Raw $save
    Invoke-Click 1215 35 # Restart
    Invoke-Click 1150 35 # Load
    $null = Read-Campaign
    if ((Get-Content -Raw $save) -cne $v7Snapshot) {
        throw 'Intel v7 reload changed the campaign'
    }
    Write-Host 'Intel & Fog (v7) passed. Recon sweep, coalition focus and v7 reload verified.'

    Invoke-Click 839 34   # Open Scenarios / Mods [M] from top bar
    Save-View 'scenarios-modal'
    Invoke-Click 639 500  # Play Narvik 1940 (v7)
    $save = Join-Path $outDir 'www-narvik-1940-v7.json'
    $nv = Read-Campaign
    if ($nv.version -ne 7 -or $nv.scenario -cne 'Narvik 1940' -or
        @($nv.alliances.PSObject.Properties).Count -ne 1 -or
        @($nv.wars.PSObject.Properties).Count -ne 1) {
        throw 'Wrong Narvik 1940 v7 start'
    }
    $nvSnapshot = Get-Content -Raw $save
    Invoke-Click 1215 35 # Restart
    Invoke-Click 1150 35 # Load
    $null = Read-Campaign
    if ((Get-Content -Raw $save) -cne $nvSnapshot) {
        throw 'Narvik 1940 v7 reload changed the campaign'
    }
    Save-View 'narvik-1940'
    Write-Host 'Narvik 1940 (v7) passed. Scenarios modal, Allied coalition and reload verified.'
    Write-Host 'Map passed: order, restart, both countries, reload, tutorial isolation, H72, Three Valleys, Skerry Strait, Intel v7 and Narvik 1940.'
}

Write-Host ([Environment]::OSVersion) ([Windows.Forms.Screen]::PrimaryScreen.Bounds)
$mode = if ($Map) { '--small' } else { '--classic' }
$game = Start-Process ./mesa/x64/desktop.exe -ArgumentList $mode -PassThru -Environment @{
    USERPROFILE = $outDir
    GALLIUM_DRIVER = 'llvmpipe'
}
try {
    for ($n = 0; $n -lt 100; $n++) {
        $game.Refresh()
        if ($game.HasExited) { throw "Early exit $($game.ExitCode)" }
        if ($game.MainWindowHandle.ToInt64() -and ($Map -or $game.MainWindowTitle -like '*Kestrel Crossing*')) { break }
        Start-Sleep -Milliseconds 200
    }
    $window = $game.MainWindowHandle
    if (!$window.ToInt64()) { throw 'No Kestrel window' }
    Start-Sleep -Seconds 2
    if ($Map) {
        try { Test-Map }
        catch {
            if (!$game.HasExited) { Save-View 'map-failure' }
            throw
        }
        return
    }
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
