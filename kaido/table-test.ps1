# The drive's table against its folders, and the helper with the real program. Only in the throwaway Windows; everything is made up.
if ($env:USERNAME -ne 'WDAGUtilityAccount') { "only in the throwaway Windows"; exit 1 }
$env:KAIDO_HOME = 'C:\t\home'; md C:\t\home -Force | Out-Null
"create vdisk file=C:\t\d.vhdx maximum=3000 type=expandable`nselect vdisk file=C:\t\d.vhdx`nattach vdisk`ncreate partition primary`nformat fs=ntfs quick label=Harbour`nassign letter=V" | Set-Content C:\t\d.txt; $o = diskpart /s C:\t\d.txt; if (-not (Test-Path V:\)) { "no extra drive: $($o | Select-Object -Last 3)" }
else {
  $d = 'V:\Harbour 写真'; md "$d\deep\er\still" -Force | Out-Null; $r = [Random]::new(5); $b = [byte[]]::new(200000)
  foreach ($i in 1..6000) { $k = $i % 40; if ($i -le 40) { md "$d\set $k" -Force | Out-Null }; $n = [int](($i * 7919) % 9000); [IO.File]::WriteAllBytes("$d\set $k\item $i.$(('png','txt','uasset','md')[$i % 4])", $b[0..$n]) }
  # free room in small pieces, then a large file that has to fill them
  foreach ($i in 1..3000) { [IO.File]::WriteAllBytes("V:\x$i", $b[0..4095]) }; $s = [IO.File]::OpenWrite('V:\fill'); $q = [byte[]]::new(1MB); try { while ($true) { $s.Write($q, 0, $q.Length) } } catch {}; try { $s.Dispose() } catch {}; foreach ($i in 1..1500) { [IO.File]::Delete("V:\x$($i * 2)") }
  $s = [IO.File]::OpenWrite("$d\in pieces.bin"); try { foreach ($i in 1..1400) { $s.Write($b, 0, 4096); $s.Flush($true) } } catch {}; try { $s.Dispose() } catch {}; [IO.File]::Delete('V:\fill')
  [IO.File]::WriteAllBytes("$d\pressed.txt", $b); compact /c "$d\pressed.txt" | Out-Null; $s = [IO.File]::Create("$d\holes.vhd"); $s.Dispose(); fsutil sparse setflag "$d\holes.vhd" | Out-Null; $s = [IO.File]::OpenWrite("$d\holes.vhd"); $s.SetLength(5GB); $s.Seek(1GB, 0) | Out-Null; $s.Write($b, 0, 100000); $s.Dispose()
  [IO.File]::WriteAllBytes("$d\streams.txt", $b[0..99]); cmd /c "type C:\Windows\System32\drivers\etc\services > `"$d\streams.txt:second`""; [IO.File]::WriteAllBytes("$d\empty.txt", @())
  # As Windows presses its programs: the file itself is one hole, its content lies in a named stream. (compact /exe does nothing in here.)
  $x = "$d\like pressed.exe"; $s = [IO.File]::Create($x); $s.Dispose(); fsutil sparse setflag $x | Out-Null; $s = [IO.File]::OpenWrite($x); $s.SetLength(5MB); $s.Dispose(); [IO.File]::WriteAllBytes("$env:TEMP\in", [byte[]]::new(409600)); cmd /c "type `"$env:TEMP\in`" > `"$($x):WofCompressedData`""
  [IO.File]::WriteAllBytes("$d\one of many.bin", $b[0..9999]); foreach ($i in 1..60) { cmd /c mklink /H "$d\deep\another long name for the very same thing, number $i.bin" "$d\one of many.bin" | Out-Null }; cmd /c mklink /J "$d\way" C:\Windows | Out-Null; cmd /c mklink "$d\sym.txt" C:\Windows\win.ini | Out-Null
  # One name of a file is written to, and the folder of the other still says what was before. And many files that two folders share, as some programs keep them.
  md "$d\copies\far" -Force | Out-Null; [IO.File]::WriteAllBytes("$d\log.txt", $b[0..99]); cmd /c mklink /H "$d\copies\far\log.txt" "$d\log.txt" | Out-Null; $s = [IO.File]::Open("$d\log.txt", 'Append'); $s.Write($b, 0, 150000); $s.Dispose(); foreach ($i in 1..300) { $k = $i % 40; New-Item -ItemType HardLink -Path "$d\copies\far\$i" -Target (Get-ChildItem "$d\set $k" -File)[$i % 100].FullName | Out-Null }
  fsutil file queryextents "$d\in pieces.bin" | Measure-Object -Line | ForEach-Object { "in pieces: $($_.Lines)" }; fsutil volume flush V: | Out-Null; Start-Sleep 2; $env:KAIDO_DRIVE = 'V'; "--- V:"; cmd /c "C:\mine\tests.exe --ignored --exact shots::table_against_folders --nocapture 2>&1" | Select-String 'table|folder|names|panicked|size|on the drive|unwrap|right:|WRONG|together|like pressed'
  # Folder by folder. Without the file that only looks pressed: this Windows doesn't know that way, so its folders can't say it. On an ordinary one they do (test folders_count_a_file_once).
  [IO.File]::Delete($x); fsutil volume flush V: | Out-Null; Start-Sleep 2
  cmd /c "C:\mine\tests.exe --ignored --exact room_test::both_ways_agree --nocapture 2>&1" | Select-String 'apart|panicked'
}
Write-VolumeCache C -EA 0; $env:KAIDO_DRIVE = 'C'; "--- C:"; cmd /c "C:\mine\tests.exe --ignored --exact shots::table_against_folders --nocapture 2>&1" | Select-String 'table:|files in folders|panicked|unwrap' | ForEach-Object { if ("$_" -match 'Err. value: 50') { 'the throwaway Windows lets nobody read its own C: that way' } else { "$_" } }
