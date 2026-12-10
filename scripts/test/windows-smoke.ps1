<#
.SYNOPSIS
  Teste de fumaça (end-to-end) do RustZoom no Windows.

.DESCRIPTION
  Inicia o RustZoom (se não estiver rodando), injeta teclado/mouse com SendInput
  e coleta evidências (capturas PNG, área de transferência, arquivos gerados).
  ATENÇÃO: o script move o mouse e pressiona teclas durante ~1 minuto.
  Não use o computador enquanto ele roda.

.PARAMETER Exe
  Caminho do rustzoom.exe (padrão: target\release\rustzoom.exe).

.PARAMETER Out
  Pasta das evidências (padrão: reports\evidence\windows).
#>
param(
    [string]$Exe = (Join-Path $PSScriptRoot "..\..\target\release\rustzoom.exe"),
    [string]$Out = (Join-Path $PSScriptRoot "..\..\reports\evidence\windows"),
    [switch]$SkipRecording
)
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Inj {
  [StructLayout(LayoutKind.Sequential)] struct MOUSEINPUT { public int dx, dy; public uint mouseData, dwFlags, time; public IntPtr extra; }
  [StructLayout(LayoutKind.Sequential)] struct KEYBDINPUT { public ushort wVk, wScan; public uint dwFlags, time; public IntPtr extra; }
  [StructLayout(LayoutKind.Explicit)] struct U { [FieldOffset(0)] public MOUSEINPUT mi; [FieldOffset(0)] public KEYBDINPUT ki; }
  [StructLayout(LayoutKind.Sequential)] struct INPUT { public uint type; public U u; }
  [DllImport("user32.dll")] static extern uint SendInput(uint n, INPUT[] i, int size);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  static void Send(INPUT i) { SendInput(1, new INPUT[]{i}, Marshal.SizeOf(typeof(INPUT))); }
  public static void Key(ushort vk, bool up) { var i = new INPUT(); i.type = 1; i.u.ki.wVk = vk; i.u.ki.dwFlags = up ? 2u : 0u; Send(i); }
  public static void Unicode(char c) { foreach (var up in new[]{false,true}) { var i = new INPUT(); i.type = 1; i.u.ki.wScan = c; i.u.ki.dwFlags = 4u | (up ? 2u : 0u); Send(i);} }
  public static void Mouse(uint flags, int data) { var i = new INPUT(); i.type = 0; i.u.mi.dwFlags = flags; i.u.mi.mouseData = (uint)data; Send(i); }
}
"@
[Inj]::SetProcessDPIAware() | Out-Null

$VK = @{ CTRL = 0x11; SHIFT = 0x10; ESC = 0x1B; TAB = 0x09; UP = 0x26 }
function Tap([int[]]$keys) { foreach ($k in $keys) { [Inj]::Key($k, $false) }; Start-Sleep -Milliseconds 40; [array]::Reverse($keys); foreach ($k in $keys) { [Inj]::Key($k, $true) }; Start-Sleep -Milliseconds 120 }
function Chord([string]$c) { Tap @($VK.CTRL, [int][char]$c) }
function TypeText([string]$t) { foreach ($ch in $t.ToCharArray()) { [Inj]::Unicode($ch); Start-Sleep -Milliseconds 15 } }
function Drag($x1, $y1, $x2, $y2, [int[]]$hold = @()) {
    foreach ($k in $hold) { [Inj]::Key($k, $false) }
    [Inj]::SetCursorPos($x1, $y1) | Out-Null; Start-Sleep -Milliseconds 60
    [Inj]::Mouse(0x0002, 0); Start-Sleep -Milliseconds 40
    for ($i = 1; $i -le 12; $i++) { [Inj]::SetCursorPos([int]($x1 + ($x2 - $x1) * $i / 12), [int]($y1 + ($y2 - $y1) * $i / 12)) | Out-Null; Start-Sleep -Milliseconds 15 }
    [Inj]::Mouse(0x0004, 0); Start-Sleep -Milliseconds 60
    foreach ($k in $hold) { [Inj]::Key($k, $true) }
    Start-Sleep -Milliseconds 100
}
function Shot([string]$name) {
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size); $g.Dispose()
    $p = Join-Path $Out "$name.png"; $bmp.Save($p, [System.Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose(); $p
}
function OverlayVisible { $h = [Inj]::FindWindow("RustZoomOverlay", [NullString]::Value); ($h -ne [IntPtr]::Zero) -and [Inj]::IsWindowVisible($h) }

$results = [ordered]@{}
function Check($name, [bool]$ok, $detail = "") { $results[$name] = @{ ok = $ok; detail = "$detail" }; "{0,-42} {1} {2}" -f $name, ($(if ($ok) { "OK" } else { "FALHOU" })), $detail }

if (-not (Get-Process rustzoom -ErrorAction SilentlyContinue)) { Start-Process $Exe; Start-Sleep -Seconds 2 }
$proc = Get-Process rustzoom
$scr = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$cx = [int]($scr.Width / 2); $cy = [int]($scr.Height / 2)
$pics = Join-Path ([Environment]::GetFolderPath('MyPictures')) 'RustZoom'
$vids = Join-Path ([Environment]::GetFolderPath('MyVideos')) 'RustZoom'
$picsBefore = @(Get-ChildItem $pics -Filter *.png -ErrorAction SilentlyContinue).Count

# 1. Zoom estático
[Inj]::SetCursorPos($cx, $cy) | Out-Null
$t0 = Get-Date; Chord '1'
$deadline = (Get-Date).AddSeconds(3); while (-not (OverlayVisible) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 5 }
$lat = ((Get-Date) - $t0).TotalMilliseconds
Check "Zoom: overlay aparece (Ctrl+1)" (OverlayVisible) ("latência até janela visível ~{0:N0} ms (inclui ~160 ms do Tap)" -f $lat)
Start-Sleep -Milliseconds 400; Shot "01_zoom_2x" | Out-Null
[Inj]::Mouse(0x0800, 120); Start-Sleep -Milliseconds 400
[Inj]::SetCursorPos($cx + 300, $cy - 150) | Out-Null; Start-Sleep -Milliseconds 300
Shot "02_zoom_2_5x_pan" | Out-Null

# 2. Desenho sobre o zoom
Drag ($cx - 300) ($cy - 100) ($cx + 200) ($cy + 50)                       # caneta livre (entra no modo desenho)
Tap @([int][char]'G'); Drag ($cx - 300) ($cy + 100) ($cx + 300) ($cy + 100) @($VK.SHIFT)   # linha verde
Tap @([int][char]'B'); Drag ($cx - 250) ($cy - 250) ($cx - 50) ($cy - 150) @($VK.CTRL)    # retângulo azul
Tap @([int][char]'O'); Drag ($cx + 50) ($cy - 250) ($cx + 250) ($cy - 150) @($VK.TAB)     # elipse laranja
Tap @([int][char]'P'); Drag ($cx - 400) ($cy + 250) ($cx - 150) ($cy + 180) @($VK.CTRL, $VK.SHIFT) # seta rosa
Tap @($VK.SHIFT, [int][char]'Y'); Drag ($cx + 50) ($cy + 200) ($cx + 400) ($cy + 200)     # marca-texto
Tap @([int][char]'R'); [Inj]::SetCursorPos($cx - 400, $cy + 320) | Out-Null; Start-Sleep -Milliseconds 100
Tap @([int][char]'T'); TypeText "RustZoom: texto ção"; Tap @($VK.ESC)
Shot "03_draw_shapes_text" | Out-Null
Check "Desenho: overlay continua ativo" (OverlayVisible)

# Undo
Chord 'Z'; Start-Sleep -Milliseconds 200; Shot "04_after_undo" | Out-Null

# 3. Copiar (Ctrl+C) e salvar (Ctrl+S)
Set-Clipboard -Value "vazio"
Chord 'C'; Start-Sleep -Milliseconds 500
$img = Get-Clipboard -Format Image
Check "Ctrl+C copia imagem" ($null -ne $img) ($(if ($img) { "$($img.Width)x$($img.Height)" }))
Chord 'S'; Start-Sleep -Milliseconds 800
$picsAfter = @(Get-ChildItem $pics -Filter *.png -ErrorAction SilentlyContinue).Count
Check "Ctrl+S salva PNG" ($picsAfter -gt $picsBefore) $pics

# Quadro branco / negro
Tap @([int][char]'W'); Start-Sleep -Milliseconds 200; Shot "05_whiteboard" | Out-Null
Tap @([int][char]'K'); Start-Sleep -Milliseconds 200; Shot "06_blackboard" | Out-Null

# Sair: Esc volta ao zoom, Esc sai
Tap @($VK.ESC); Start-Sleep -Milliseconds 150; Tap @($VK.ESC); Start-Sleep -Milliseconds 300
Check "Esc encerra o zoom" (-not (OverlayVisible))

# 4. Desenhar sem zoom (Ctrl+2)
Chord '2'; Start-Sleep -Milliseconds 500
Check "Desenhar sem zoom (Ctrl+2)" (OverlayVisible)
Drag ($cx - 200) ($cy) ($cx + 200) ($cy) @($VK.CTRL, $VK.SHIFT)
Shot "07_draw_nozoom" | Out-Null
Tap @($VK.ESC); Start-Sleep -Milliseconds 300
Check "Esc encerra o desenho" (-not (OverlayVisible))

# 5. Recorte para a área de transferência (Ctrl+6)
Set-Clipboard -Value "vazio"
Chord '6'; Start-Sleep -Milliseconds 500
Drag ($cx - 200) ($cy - 100) ($cx + 200) ($cy + 100)
Start-Sleep -Milliseconds 600
$img = Get-Clipboard -Format Image
Check "Recorte copia região 400x200" ($null -ne $img -and $img.Width -eq 400 -and $img.Height -eq 200) ($(if ($img) { "$($img.Width)x$($img.Height)" }))
Check "Recorte fecha o overlay" (-not (OverlayVisible))

# 6. Temporizador (Ctrl+3)
Chord '3'; Start-Sleep -Milliseconds 700
Check "Temporizador abre (Ctrl+3)" (OverlayVisible)
Shot "08_timer" | Out-Null
Tap @([int][char]' '); Start-Sleep -Milliseconds 300; Shot "09_timer_paused" | Out-Null
Tap @([int][char]'H'); Start-Sleep -Milliseconds 300
Check "Temporizador oculta com H" (-not (OverlayVisible))
Chord '3'; Start-Sleep -Milliseconds 600
Check "Ctrl+3 reabre o temporizador" (OverlayVisible)
Tap @($VK.ESC); Start-Sleep -Milliseconds 300
Check "Esc cancela o temporizador" (-not (OverlayVisible))

# 7. Live Zoom (Ctrl+4)
Chord '4'; Start-Sleep -Milliseconds 800
[Inj]::SetCursorPos($cx + 200, $cy + 100) | Out-Null; Start-Sleep -Milliseconds 500
Shot "10_live_zoom_gdi" | Out-Null
Chord '4'; Start-Sleep -Milliseconds 300
Check "Live Zoom liga/desliga sem erro (processo vivo)" (-not $proc.HasExited)

# 8. Gravação (Ctrl+5)
if (-not $SkipRecording) {
    $vidsBefore = @(Get-ChildItem $vids -Filter *.mp4 -ErrorAction SilentlyContinue)
    Chord '5'; Start-Sleep -Seconds 1
    $h = [Inj]::FindWindow("RustZoomRecIndicator", [NullString]::Value)
    Check "Indicador de gravação visível" ($h -ne [IntPtr]::Zero -and [Inj]::IsWindowVisible($h))
    for ($i = 0; $i -lt 20; $i++) { [Inj]::SetCursorPos($cx - 300 + $i * 30, $cy + [int](100 * [Math]::Sin($i / 3))) | Out-Null; Start-Sleep -Milliseconds 150 }
    Chord '5'; Start-Sleep -Seconds 3
    $new = @(Get-ChildItem $vids -Filter *.mp4 -ErrorAction SilentlyContinue | Where-Object { $vidsBefore.FullName -notcontains $_.FullName })
    $ok = $new.Count -ge 1 -and $new[0].Length -gt 10000
    Check "Gravação gera MP4" $ok ($(if ($new) { "$($new[0].Name) $([int]($new[0].Length/1KB)) KB" }))
    if ($new) { $new[0].FullName | Set-Content (Join-Path $Out "last_recording.txt") }
}

$proc.Refresh()
Check "Processo continua vivo" (-not $proc.HasExited)
$results | ConvertTo-Json -Depth 3 | Set-Content (Join-Path $Out "smoke_results.json") -Encoding utf8
"Evidências em $Out"
