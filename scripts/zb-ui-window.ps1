# Window helper for scripts/zb-ui.mjs. Every action here avoids activation: the
# app is never brought to the foreground. A minimized window is "parked" by
# restoring it without activation at an off-screen position, so WebView2 keeps
# rendering while the user still sees it as minimized.
param(
  [string]$Action = "state",
  [string]$ProcessName = "zombiebuddy-pro",
  [string]$SavePath = ""
)

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class ZbWin {
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X; public int Y; }
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left; public int Top; public int Right; public int Bottom; }
  [StructLayout(LayoutKind.Sequential)] public struct WINDOWPLACEMENT {
    public int length; public int flags; public int showCmd;
    public POINT ptMinPosition; public POINT ptMaxPosition; public RECT rcNormalPosition;
  }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowPlacement(IntPtr h, ref WINDOWPLACEMENT p);
  [DllImport("user32.dll")] public static extern bool SetWindowPlacement(IntPtr h, ref WINDOWPLACEMENT p);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
}
"@

# Locate the window through the process: PowerShell turns $null into "" for a
# [string] argument, so FindWindow with a "null" class never matches.
$proc = Get-Process -Name $ProcessName -ErrorAction SilentlyContinue |
  Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $proc) { Write-Output "notfound"; exit 2 }
$h = $proc.MainWindowHandle

$size = [Runtime.InteropServices.Marshal]::SizeOf([type][ZbWin+WINDOWPLACEMENT])
$p = New-Object ZbWin+WINDOWPLACEMENT
$p.length = $size
[void][ZbWin]::GetWindowPlacement($h, [ref]$p)

function Read-Placement {
  $fresh = New-Object ZbWin+WINDOWPLACEMENT
  $fresh.length = $size
  [void][ZbWin]::GetWindowPlacement($h, [ref]$fresh)
  return $fresh
}

function Describe($placement) {
  $r = $placement.rcNormalPosition
  "iconic=$([ZbWin]::IsIconic($h)) visible=$([ZbWin]::IsWindowVisible($h)) showCmd=$($placement.showCmd) rect=$($r.Left),$($r.Top),$($r.Right),$($r.Bottom) fgApp=$([ZbWin]::GetForegroundWindow() -eq $h)"
}

switch ($Action) {
  "state" { Describe $p }
  # SW_SHOWNOACTIVATE: restore at the last position, no focus change
  "restore" { [void][ZbWin]::ShowWindow($h, 4); Start-Sleep -Milliseconds 150; Describe $p }
  # SW_SHOWMINNOACTIVE: minimize, no focus change
  "minimize" { [void][ZbWin]::ShowWindow($h, 7); Start-Sleep -Milliseconds 150; Describe $p }
  # restore off-screen so the page keeps rendering while the user sees nothing
  "park" {
    if ($SavePath -eq "") { Write-Output "nosavepath"; exit 2 }
    $p | Select-Object length, flags, showCmd, ptMinPosition, ptMaxPosition, rcNormalPosition | ConvertTo-Json -Compress | Set-Content -Path $SavePath -Encoding ASCII
    if (-not [ZbWin]::IsIconic($h)) { Write-Output "parked-visible"; exit 0 }
    $r = $p.rcNormalPosition
    $w = $r.Right - $r.Left
    $hh = $r.Bottom - $r.Top
    $r.Left = -20000
    $r.Top = -20000
    $r.Right = -20000 + $w
    $r.Bottom = -20000 + $hh
    $p.showCmd = 4
    $p.rcNormalPosition = $r
    [void][ZbWin]::SetWindowPlacement($h, [ref]$p)
    Write-Output "parked"
  }
  "unpark" {
    if ($SavePath -eq "") { Write-Output "nosavepath"; exit 2 }
    if (-not (Test-Path $SavePath)) { Write-Output "nothing"; exit 0 }
    $o = Get-Content -Path $SavePath -Raw | ConvertFrom-Json
    $q = New-Object ZbWin+WINDOWPLACEMENT
    $q.length = $size
    $q.flags = $o.flags
    $q.showCmd = $o.showCmd
    $q.ptMinPosition = New-Object ZbWin+POINT
    $q.ptMinPosition.X = $o.ptMinPosition.X; $q.ptMinPosition.Y = $o.ptMinPosition.Y
    $q.ptMaxPosition = New-Object ZbWin+POINT
    $q.ptMaxPosition.X = $o.ptMaxPosition.X; $q.ptMaxPosition.Y = $o.ptMaxPosition.Y
    $r = New-Object ZbWin+RECT
    $r.Left = $o.rcNormalPosition.Left; $r.Top = $o.rcNormalPosition.Top
    $r.Right = $o.rcNormalPosition.Right; $r.Bottom = $o.rcNormalPosition.Bottom
    $q.rcNormalPosition = $r
    # SW_SHOWMINIMIZED (2) activates the window, which would pull the app in
    # front of whatever the user is doing. Minimise without activation instead;
    # the placement still carries the real normal position.
    if ($q.showCmd -eq 2) { $q.showCmd = 7 }
    [void][ZbWin]::SetWindowPlacement($h, [ref]$q)
    Remove-Item -Path $SavePath -ErrorAction SilentlyContinue
    Describe (Read-Placement)
  }
  # place <left,top,right,bottom>: move to a workspace rectangle, no activation
  "place" {
    $v = ($SavePath -split ",") | ForEach-Object { [int]$_ }
    if ($v.Count -ne 4) { Write-Output "need left,top,right,bottom in -SavePath"; exit 2 }
    $r = New-Object ZbWin+RECT
    $r.Left = $v[0]; $r.Top = $v[1]; $r.Right = $v[2]; $r.Bottom = $v[3]
    $p.showCmd = 4
    $p.rcNormalPosition = $r
    [void][ZbWin]::SetWindowPlacement($h, [ref]$p)
    Start-Sleep -Milliseconds 150
    Describe $p
  }
  default { Write-Output "unknown action: $Action"; exit 2 }
}
