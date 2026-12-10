<#
.SYNOPSIS
  Medições objetivas de desempenho do RustZoom no Windows.

.DESCRIPTION
  Inicia uma instância nova do RustZoom e mede: inicialização, CPU/memória em
  repouso, latência de ativação do zoom, CPU no zoom estático, no Live Zoom e
  durante a gravação, memória após uso e tempo de encerramento (WM_CLOSE).
  Usa SendInput (teclado/mouse) por ~45 s: não use o computador enquanto roda.
  A gravação curta gerada fica em <Vídeos>\RustZoom (arquivo do usuário).

.PARAMETER Exe
  Caminho do rustzoom.exe (padrão: target\release\rustzoom.exe).
#>
param(
    [string]$Exe = (Join-Path $PSScriptRoot '..\..\target\release\rustzoom.exe'),
    [string]$Out = (Join-Path $PSScriptRoot '..\..\reports\evidence\windows\perf_results.json')
)
$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path $Exe).Path

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class PerfInj {
  [StructLayout(LayoutKind.Sequential)] struct KEYBDINPUT { public ushort wVk, wScan; public uint dwFlags, time; public IntPtr extra; }
  [StructLayout(LayoutKind.Sequential)] struct MOUSEINPUT { public int dx, dy; public uint mouseData, dwFlags, time; public IntPtr extra; }
  [StructLayout(LayoutKind.Explicit)] struct U { [FieldOffset(0)] public MOUSEINPUT mi; [FieldOffset(0)] public KEYBDINPUT ki; }
  [StructLayout(LayoutKind.Sequential)] struct INPUT { public uint type; public U u; }
  [DllImport("user32.dll")] static extern uint SendInput(uint n, INPUT[] i, int size);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  public static void Key(ushort vk, bool up) { var i = new INPUT(); i.type = 1; i.u.ki.wVk = vk; i.u.ki.dwFlags = up ? 2u : 0u; SendInput(1, new INPUT[]{i}, Marshal.SizeOf(typeof(INPUT))); }
}
"@
[PerfInj]::SetProcessDPIAware() | Out-Null
Add-Type -AssemblyName System.Windows.Forms
$scr = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$cx = [int]($scr.Width / 2); $cy = [int]($scr.Height / 2)

function Chord([char]$c) { [PerfInj]::Key(0x11, $false); [PerfInj]::Key([uint16][char]$c, $false); Start-Sleep -Milliseconds 30; [PerfInj]::Key([uint16][char]$c, $true); [PerfInj]::Key(0x11, $true) }
function Visible([string]$cls) { $h = [PerfInj]::FindWindow($cls, [NullString]::Value); ($h -ne [IntPtr]::Zero) -and [PerfInj]::IsWindowVisible($h) }
function Wiggle([int]$ms) {
    $sw = [Diagnostics.Stopwatch]::StartNew(); $i = 0
    while ($sw.ElapsedMilliseconds -lt $ms) { [PerfInj]::SetCursorPos($cx + [int](300 * [Math]::Sin($i / 10)), $cy + [int](150 * [Math]::Cos($i / 13))) | Out-Null; $i++; Start-Sleep -Milliseconds 16 }
}
function Measure-Cpu($p, [scriptblock]$during, [int]$ms) {
    $p.Refresh(); $c0 = $p.TotalProcessorTime.TotalMilliseconds; $t0 = [Diagnostics.Stopwatch]::StartNew()
    & $during $ms
    $p.Refresh(); $cpu = $p.TotalProcessorTime.TotalMilliseconds - $c0; $wall = $t0.ElapsedMilliseconds
    [ordered]@{ cpu_ms = [math]::Round($cpu); wall_ms = $wall; cpu_pct_one_core = [math]::Round(100 * $cpu / $wall, 1)
        cpu_pct_total = [math]::Round(100 * $cpu / $wall / [Environment]::ProcessorCount, 2); working_set_mb = [math]::Round($p.WorkingSet64 / 1MB, 1)
        private_mb = [math]::Round($p.PrivateMemorySize64 / 1MB, 1) }
}

# Usa somente uma instância nova, iniciada por este script.
if (Get-Process rustzoom -ErrorAction SilentlyContinue) { throw 'Feche o RustZoom em execução antes de medir (instância única).' }
$r = [ordered]@{ exe = $Exe; exe_bytes = (Get-Item $Exe).Length; cpus = [Environment]::ProcessorCount; screen = "$($scr.Width)x$($scr.Height)"; date = (Get-Date).ToString('s') }

$sw = [Diagnostics.Stopwatch]::StartNew()
$p = Start-Process $Exe -PassThru
$p.WaitForInputIdle(10000) | Out-Null
$r.startup_input_idle_ms = $sw.ElapsedMilliseconds
Start-Sleep -Seconds 2

$r.idle = Measure-Cpu $p { param($ms) Start-Sleep -Milliseconds $ms } 10000
$p.Refresh(); $r.idle.threads = $p.Threads.Count; $r.idle.handles = $p.HandleCount

# Latência de ativação do zoom: do Ctrl+1 até a janela de overlay ficar visível.
$lat = @()
for ($k = 0; $k -lt 5; $k++) {
    [PerfInj]::SetCursorPos($cx, $cy) | Out-Null; Start-Sleep -Milliseconds 300
    $t = [Diagnostics.Stopwatch]::StartNew(); Chord '1'
    while (-not (Visible 'RustZoomOverlay') -and $t.ElapsedMilliseconds -lt 3000) { Start-Sleep -Milliseconds 2 }
    $lat += $t.ElapsedMilliseconds
    Start-Sleep -Milliseconds 400; [PerfInj]::Key(0x1B, $false); [PerfInj]::Key(0x1B, $true); Start-Sleep -Milliseconds 500
}
$r.zoom_activation_ms = [ordered]@{ samples = $lat; median = ($lat | Sort-Object)[2] }

Chord '1'; Start-Sleep -Milliseconds 600
$r.static_zoom_moving_mouse = Measure-Cpu $p { param($ms) Wiggle $ms } 5000
[PerfInj]::Key(0x1B, $false); [PerfInj]::Key(0x1B, $true); Start-Sleep -Milliseconds 500

Chord '4'; Start-Sleep -Milliseconds 800
$r.live_zoom_moving_mouse = Measure-Cpu $p { param($ms) Wiggle $ms } 5000
Chord '4'; Start-Sleep -Milliseconds 800

$log = Join-Path $env:APPDATA 'RustZoom\rustzoom.log'
Chord '5'; Start-Sleep -Milliseconds 500
$r.recording_moving_mouse = Measure-Cpu $p { param($ms) Wiggle $ms } 6000
Chord '5'; Start-Sleep -Seconds 3
$line = Get-Content $log -Tail 5 | Where-Object { $_ -match 'gravação concluída' } | Select-Object -Last 1
if ($line -match '(\d+) quadros, ([\d.]+)s, (\d+x\d+)') {
    $r.recording_result = [ordered]@{ frames = [int]$Matches[1]; seconds = [double]$Matches[2]; size = $Matches[3]; effective_fps = [math]::Round([int]$Matches[1] / [double]$Matches[2], 1) }
}

Start-Sleep -Seconds 3
$r.after_use_idle = Measure-Cpu $p { param($ms) Start-Sleep -Milliseconds $ms } 5000

# Encerramento gracioso: WM_CLOSE na janela oculta principal.
$h = [PerfInj]::FindWindow('RustZoomMain', [NullString]::Value)
$t = [Diagnostics.Stopwatch]::StartNew()
[PerfInj]::PostMessage($h, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
$exited = $p.WaitForExit(10000)
$r.shutdown = [ordered]@{ graceful = $exited; ms = $t.ElapsedMilliseconds; exit_code = $(if ($exited) { $p.ExitCode } else { $null }) }
if (-not $exited) { Stop-Process -Id $p.Id -Force }
$r.orphan_processes = @(Get-Process rustzoom -ErrorAction SilentlyContinue).Count

$r | ConvertTo-Json -Depth 4 | Set-Content -Encoding utf8 $Out
$r | ConvertTo-Json -Depth 4
