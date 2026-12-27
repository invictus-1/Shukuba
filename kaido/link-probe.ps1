# What Windows itself does with links when it moves things to another drive. Only in the throwaway Windows, only made-up files.
$ErrorActionPreference = 'Continue'; $out = 'C:\t'; md $out -Force | Out-Null
"create vdisk file=C:\t\v.vhdx maximum=300 type=expandable`nselect vdisk file=C:\t\v.vhdx`nattach vdisk`ncreate partition primary`nformat fs=ntfs quick`nassign letter=V" | Set-Content C:\t\d.txt; diskpart /s C:\t\d.txt | Out-Null
"V: is there: $(Test-Path V:\)"
$sh = New-Object -ComObject Shell.Application
function Try_($name, $make, $way) {
  $s = "C:\t\$name"; $e = "C:\t\else $name"; $to = "V:\$name"; md $s, $e, "$e\deep", $to -Force | Out-Null; 'kept' | Set-Content "$e\kept.txt"; 'kept' | Set-Content "$e\deep\kept.txt"; 'x' | Set-Content "$s\f.txt"
  & $make $s $e | Out-Null
  $items = @(Get-ChildItem $s -Force | % FullName)
  if ($way -eq 'move') { foreach ($i in $items) { $sh.Namespace($to).MoveHere($i, 0x614) } } else { foreach ($i in $items) { $sh.Namespace($to).CopyHere($i, 0x614) } }
  $sw = [Diagnostics.Stopwatch]::StartNew(); while ($sw.ElapsedMilliseconds -lt 5000 -and -not (Test-Path "$to\f.txt")) { Start-Sleep -m 100 }; Start-Sleep -m 1500
  $left = @(Get-ChildItem $e -Recurse -File -Force).Count
  "{0,-26} {1}: what the link leads to has {2} of 2 files; {3}" -f $name, $way, $left, $(if ($left -eq 2) { 'whole' } else { 'EMPTIED' })
  "     at the source: $((Get-ChildItem $s -Recurse -Force | % { $_.FullName.Substring($s.Length) + $(if ($_.LinkType) { ' (' + $_.LinkType + ')' }) }) -join ', ')"
  "     arrived: $((Get-ChildItem $to -Recurse -Force | % { $_.FullName.Substring($to.Length) + $(if ($_.LinkType) { ' (' + $_.LinkType + ')' }) }) -join ', ')"
}
Try_ 'junction on top'    { param($s, $e) cmd /c mklink /J "$s\way" $e } move
Try_ 'junction in folder' { param($s, $e) md "$s\in\deeper"; cmd /c mklink /J "$s\in\deeper\way" $e } move
Try_ 'dir link on top'    { param($s, $e) cmd /c mklink /D "$s\way" $e } move
Try_ 'dir link in folder' { param($s, $e) md "$s\in"; cmd /c mklink /D "$s\in\way" $e } move
Try_ 'file link on top'   { param($s, $e) cmd /c mklink "$s\way.txt" "$e\kept.txt" } move
Try_ 'file link in folder' { param($s, $e) md "$s\in"; cmd /c mklink "$s\in\way.txt" "$e\kept.txt" } move
Try_ 'junction copied'    { param($s, $e) cmd /c mklink /J "$s\way" $e } copy
'0 bad'
