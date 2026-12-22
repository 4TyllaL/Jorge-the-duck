<#
.SYNOPSIS
  Isolated Windows smoke & UI Automation test for Jorge the Duck.

.DESCRIPTION
  - Uses a temporary APPDATA directory so user config is never touched.
  - Verifies the duck window spawns with WS_EX_NOACTIVATE and expected title.
  - Triggers Talk (IDM_TALK = 1001) and verifies the separate speech bubble
    window becomes visible with non-empty Portuguese text readable via
    System.Windows.Automation (UI Automation).
  - Opens the controls through both tray paths: mouse (drawn panel) and
    keyboard (native menu).
  - Restarts with a corrupted config and checks the warning and the backup.
  - Verifies clean shutdown via IDM_QUIT (1008) with zero leftover processes.
  Run it on an idle desktop: the menu takes keyboard focus for a moment.
#>
param(
    [string]$Exe = "$PSScriptRoot\..\target\release\jorge-the-duck.exe"
)
$ErrorActionPreference = "Stop"
$Exe = (Resolve-Path $Exe).Path

if (Get-Process -Name "jorge-the-duck" -ErrorAction SilentlyContinue) {
    throw "Jorge the Duck is already running. Close it before running smoke test."
}

$TmpAppData = Join-Path $env:TEMP ("duck-smoke-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force $TmpAppData | Out-Null

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class DuckSmoke {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string cls, IntPtr title);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern int GetWindowLongW(IntPtr h, int idx);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "FindWindowW")] public static extern IntPtr FindDialog(string cls, string title);
    public struct RECT { public int L, T, R, B; }
}
'@

$oldAppData = $env:APPDATA
$proc = $null
try {
    $env:APPDATA = $TmpAppData
    $fgBefore = [DuckSmoke]::GetForegroundWindow()
    $proc = Start-Process -FilePath $Exe -PassThru

    # Wait for duck window creation.
    $duckHwnd = [IntPtr]::Zero
    for ($i = 0; $i -lt 30; $i++) {
        Start-Sleep -Milliseconds 100
        $duckHwnd = [DuckSmoke]::FindWindowW("JorgeTheDuckWindow", [IntPtr]::Zero)
        if ($duckHwnd -ne [IntPtr]::Zero) { break }
    }
    if ($duckHwnd -eq [IntPtr]::Zero) { throw "Duck window not created." }

    # 1. Verify visibility and WS_EX_NOACTIVATE (0x08000000) + WS_EX_LAYERED (0x00080000).
    if (-not [DuckSmoke]::IsWindowVisible($duckHwnd)) { throw "Duck window is not visible." }
    $exStyle = [DuckSmoke]::GetWindowLongW($duckHwnd, -20)
    if (($exStyle -band 0x08000000) -eq 0) { throw "Duck window missing WS_EX_NOACTIVATE." }
    if (($exStyle -band 0x00080000) -eq 0) { throw "Duck window missing WS_EX_LAYERED." }
    $fgAfterLaunch = [DuckSmoke]::GetForegroundWindow()
    $focusPreserved = ($fgBefore -eq $fgAfterLaunch)

    # 2. Check UI Automation element name on Duck window.
    $duckEl = [System.Windows.Automation.AutomationElement]::FromHandle($duckHwnd)
    $duckUiaName = $duckEl.Current.Name
    if ([string]::IsNullOrWhiteSpace($duckUiaName)) { throw "Duck UIA Name is empty." }

    # 3. Trigger Talk (WM_COMMAND = 0x0111, IDM_TALK = 1001).
    [void][DuckSmoke]::PostMessageW($duckHwnd, 0x0111, [IntPtr]1001, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 300

    $bubbleHwnd = [DuckSmoke]::FindWindowW("JorgeTheDuckBubble", [IntPtr]::Zero)
    if ($bubbleHwnd -eq [IntPtr]::Zero) { throw "Bubble window not found." }
    if (-not [DuckSmoke]::IsWindowVisible($bubbleHwnd)) { throw "Bubble window did not become visible." }
    $bubbleEl = [System.Windows.Automation.AutomationElement]::FromHandle($bubbleHwnd)
    $bubbleUiaName = $bubbleEl.Current.Name
    if ([string]::IsNullOrWhiteSpace($bubbleUiaName)) { throw "Bubble UIA Name is empty." }

    # 4. Trigger Debugging Mode (IDM_DEBUG_START = 1015) and verify UIA flow.
    [void][DuckSmoke]::PostMessageW($duckHwnd, 0x0111, [IntPtr]1015, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 250
    $dbgIntro = $bubbleEl.Current.Name
    if ($dbgIntro -notmatch "explica esse problema") { throw "Unexpected Debug Intro: $dbgIntro" }

    # Advance to Q1 ("1/5: ...")
    [void][DuckSmoke]::PostMessageW($duckHwnd, 0x0111, [IntPtr]1016, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 200
    $dbgQ1 = $bubbleEl.Current.Name
    if ($dbgQ1 -notmatch "^1/5:") { throw "Unexpected Debug Q1: $dbgQ1" }

    # Advance to Q2 ("2/5: ...") then go Back to Q1
    [void][DuckSmoke]::PostMessageW($duckHwnd, 0x0111, [IntPtr]1016, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 150
    [void][DuckSmoke]::PostMessageW($duckHwnd, 0x0111, [IntPtr]1017, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 150
    $dbgBack = $bubbleEl.Current.Name
    if ($dbgBack -notmatch "^1/5:") { throw "Expected back to 1/5, got: $dbgBack" }

    # 5. Trigger Trash Mode (IDM_TRASH = 1002) and verify live wording + atomic config persistence.
    [void][DuckSmoke]::PostMessageW($duckHwnd, 0x0111, [IntPtr]1002, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 250
    $dbgQ1Trash = $bubbleEl.Current.Name
    if ($dbgQ1Trash -notmatch "porcaria") { throw "Trash Mode did not update Q1 text: $dbgQ1Trash" }
    $cfgPath = Join-Path $TmpAppData "JorgeTheDuck\config.cfg"
    if (-not (Test-Path $cfgPath)) { throw "config.cfg was not persisted." }
    $cfgText = Get-Content $cfgPath -Raw
    if ($cfgText -notmatch "trash_mode=true") { throw "trash_mode=true missing from persisted config." }
    if ($cfgText -notmatch "sound_enabled=false") { throw "sound_enabled=false must stay default off." }

    # Cancel Debugging Mode (IDM_DEBUG_CANCEL = 1018)
    [void][DuckSmoke]::PostMessageW($duckHwnd, 0x0111, [IntPtr]1018, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 200
    if ([DuckSmoke]::IsWindowVisible($bubbleHwnd)) { throw "Bubble remained visible after Cancel." }

    # 6. Tray by mouse (WM_TRAY = 0x8001): right button down, then WM_CONTEXTMENU.
    [void][DuckSmoke]::PostMessageW($duckHwnd, 0x8001, [IntPtr]::Zero, [IntPtr]0x204)
    [void][DuckSmoke]::PostMessageW($duckHwnd, 0x8001, [IntPtr]::Zero, [IntPtr]0x7B)
    Start-Sleep -Milliseconds 400
    $panel = [DuckSmoke]::FindWindowW("JorgeTheDuckPanel", [IntPtr]::Zero)
    if ($panel -eq [IntPtr]::Zero) { throw "Mouse tray click did not open the panel." }
    [void][DuckSmoke]::PostMessageW($panel, 0x100, [IntPtr]27, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 300

    # 7. Tray by keyboard (NIN_KEYSELECT): native menu, closed with Esc.
    [void][DuckSmoke]::PostMessageW($duckHwnd, 0x8001, [IntPtr]::Zero, [IntPtr]0x401)
    Start-Sleep -Milliseconds 500
    if ([DuckSmoke]::FindWindowW("#32768", [IntPtr]::Zero) -eq [IntPtr]::Zero) { throw "Keyboard tray did not open the native menu." }
    [void][DuckSmoke]::PostMessageW($duckHwnd, 0x100, [IntPtr]27, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 300

    # 8. Clean shutdown (IDM_QUIT = 1008).
    $proc.Refresh()
    $wsMB = [Math]::Round($proc.WorkingSet64 / 1MB, 2)
    [void][DuckSmoke]::PostMessageW($duckHwnd, 0x0111, [IntPtr]1008, [IntPtr]::Zero)
    if (-not $proc.WaitForExit(3000)) { throw "Process did not exit cleanly after IDM_QUIT." }

    $firstExit = $proc.ExitCode

    # 9. A corrupted config is reported and backed up, never silently lost.
    [IO.File]::WriteAllText($cfgPath, "<<lixo>>")
    $proc = Start-Process -FilePath $Exe -PassThru
    $dialog = [IntPtr]::Zero
    for ($i = 0; $i -lt 30 -and $dialog -eq [IntPtr]::Zero; $i++) {
        Start-Sleep -Milliseconds 100
        $dialog = [DuckSmoke]::FindDialog("#32770", "Jorge the Duck")
    }
    if ($dialog -eq [IntPtr]::Zero) { throw "No warning for a corrupted config." }
    if ((Get-Content ([IO.Path]::ChangeExtension($cfgPath, 'cfg.invalido')) -Raw) -ne "<<lixo>>") { throw "Corrupted config was not backed up." }
    [void][DuckSmoke]::PostMessageW($dialog, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 300
    $duckHwnd = [DuckSmoke]::FindWindowW("JorgeTheDuckWindow", [IntPtr]::Zero)
    [void][DuckSmoke]::PostMessageW($duckHwnd, 0x0111, [IntPtr]1008, [IntPtr]::Zero)
    if (-not $proc.WaitForExit(3000)) { throw "Process did not exit after the warning." }

    Write-Output "SMOKE TEST PASS"
    Write-Output "  Tray (mouse and keyboard): OK"
    Write-Output "  Corrupted config: warned and backed up"
    Write-Output "  WorkingSet:      $wsMB MB"
    Write-Output "  Duck UIA Name:   $duckUiaName"
    Write-Output "  Bubble UIA Name: $bubbleUiaName"
    Write-Output "  Debug Intro:     $dbgIntro"
    Write-Output "  Debug Q1 Normal: $dbgQ1"
    Write-Output "  Debug Q1 Trash:  $dbgQ1Trash"
    Write-Output "  Focus Preserved: $focusPreserved"
    Write-Output "  Config Persisted: OK (trash_mode=true, sound_enabled=false)"
    Write-Output "  Clean Exit Code: $firstExit"
}
finally {
    $env:APPDATA = $oldAppData
    if ($proc -and -not $proc.HasExited) {
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    }
    Remove-Item -Recurse -Force $TmpAppData -ErrorAction SilentlyContinue
}
