# Turns a built motor.exe into bin\ISORA.exe: a program without a console and
# with the logo as its icon.
#   tools\save.ps1 -Built <motor.exe>
param([string] $Built, [string] $Final)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$new = "$root\bin\ISORA.nuevo.exe"; $final = if ($Final) { $Final } else { "$root\bin\ISORA.exe" }
$b = [IO.File]::ReadAllBytes($Built)
$b[[BitConverter]::ToInt32($b, 0x3C) + 0x5C] = 2
[IO.File]::WriteAllBytes($new, $b)
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Res {
  [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)] public static extern IntPtr BeginUpdateResource(string f, bool clear);
  [DllImport("kernel32.dll", SetLastError=true)] public static extern bool UpdateResource(IntPtr h, IntPtr type, IntPtr name, ushort lang, byte[] data, uint n);
  [DllImport("kernel32.dll", SetLastError=true)] public static extern bool EndUpdateResource(IntPtr h, bool discard);
}
"@
# The version sheet, whose description the Task Manager shows. Each block is its
# length, the length of its value, its kind, its name and what it holds, all
# in steps of four bytes.
$text = [Text.Encoding]::Unicode
function New-Block([string] $name, [byte[]] $value, [int] $count, [int] $kind, [byte[]] $inside) {
    $o = New-Object Collections.Generic.List[byte]
    $o.AddRange([byte[]](0, 0)); $o.AddRange([BitConverter]::GetBytes([uint16]$count)); $o.AddRange([BitConverter]::GetBytes([uint16]$kind))
    $o.AddRange($text.GetBytes("$name`0")); while ($o.Count % 4) { $o.Add(0) }
    if ($value) { $o.AddRange($value) }
    if ($inside) { while ($o.Count % 4) { $o.Add(0) }; $o.AddRange($inside) }
    $size = [BitConverter]::GetBytes([uint16]$o.Count); $o[0] = $size[0]; $o[1] = $size[1]
    while ($o.Count % 4) { $o.Add(0) }
    , $o.ToArray()
}
function New-Line([string] $name, [string] $value) { New-Block $name $text.GetBytes("$value`0") ($value.Length + 1) 1 $null }
$lines = @(@('FileDescription', 'Isora Browser'), @('ProductName', 'Isora Browser'), @('InternalName', 'ISORA'), @('OriginalFilename', 'ISORA.exe'), @('FileVersion', '1.0.0.0'), @('ProductVersion', '1.0.0.0'))
$all = New-Object Collections.Generic.List[byte]; foreach ($line in $lines) { $all.AddRange([byte[]](New-Line $line[0] $line[1])) }
$strings = New-Block 'StringFileInfo' $null 0 1 (New-Block '040904B0' $null 0 1 $all.ToArray())
$vars = New-Block 'VarFileInfo' $null 0 1 (New-Block 'Translation' ([byte[]](9, 4, 0xB0, 4)) 4 0 $null)
$fixed = New-Object Collections.Generic.List[byte]
foreach ($n in 4277077181, 65536, 65536, 0, 65536, 0, 63, 0, 262148, 1, 0, 0, 0) { $fixed.AddRange([BitConverter]::GetBytes([uint32]$n)) }
$sheet = New-Block 'VS_VERSION_INFO' $fixed.ToArray() 52 0 ([byte[]]($strings + $vars))

# An .ico entry ends in the offset of its picture; a resource wants its number.
$ico = [IO.File]::ReadAllBytes("$root\assets\isora.ico")
$count = [BitConverter]::ToUInt16($ico, 4)
$group = New-Object Collections.Generic.List[byte]
$group.AddRange([byte[]]$ico[0..5])
$h = [Res]::BeginUpdateResource($new, $false)
if ($h -eq [IntPtr]::Zero) { throw 'BeginUpdateResource' }
for ($i = 0; $i -lt $count; $i++) {
    $at = 6 + 16 * $i; $size = [BitConverter]::ToInt32($ico, $at + 8); $from = [BitConverter]::ToInt32($ico, $at + 12)
    $data = New-Object byte[] $size; [Array]::Copy($ico, $from, $data, 0, $size)
    if (-not [Res]::UpdateResource($h, [IntPtr]3, [IntPtr]($i + 1), 0, $data, $size)) { throw 'UpdateResource' }
    $group.AddRange([byte[]]$ico[$at..($at + 11)]); $group.AddRange([BitConverter]::GetBytes([uint16]($i + 1)))
}
if (-not [Res]::UpdateResource($h, [IntPtr]14, [IntPtr]1, 0, $group.ToArray(), $group.Count)) { throw 'UpdateResource' }
# In the language of Blood's own sheet, which it replaces.
if (-not [Res]::UpdateResource($h, [IntPtr]16, [IntPtr]1, 1033, $sheet, $sheet.Length)) { throw 'UpdateResource' }
if (-not [Res]::EndUpdateResource($h, $false)) { throw 'EndUpdateResource' }
# The program of the cells goes with it: without it pictures and scripts of our
# own engine do not work.
$cell = "$(Split-Path $Built -Parent)\ISORA.celda.exe"; $its = "$(Split-Path $final -Parent)\ISORA.celda.exe"
if (-not (Test-Path $cell)) { throw "Falta $cell" }
if (Test-Path $its) { try { Remove-Item $its -ErrorAction Stop } catch { Move-Item $its "$its.$(Get-Date -Format HHmmss).viejo" } }
Copy-Item $cell $its
# A running program can be renamed but not replaced.
if (Test-Path $final) { try { Remove-Item $final -ErrorAction Stop } catch { Move-Item $final "$final.$(Get-Date -Format HHmmss).viejo" } }
Move-Item $new $final
"$final $((Get-Item $final).Length) bytes"