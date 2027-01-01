# What Kaidō says comes back against what a drive really gives back, and how fast many small files go. Only in the throwaway Windows; the drive is made up.
if ($env:USERNAME -ne 'WDAGUtilityAccount') { "only in the throwaway Windows"; exit 1 }
$script:bad = 0; function Say($ok, $s) { if ($ok) { "ok   $s" } else { "BAD  $s"; $script:bad++ } }
md C:\t -Force | Out-Null; "create vdisk file=C:\t\ntfs.vhdx maximum=3000 type=expandable`nselect vdisk file=C:\t\ntfs.vhdx`nattach vdisk`ncreate partition primary`nformat fs=ntfs quick label=Harbour`nassign letter=W" | Set-Content C:\t\d.txt; diskpart /s C:\t\d.txt | Out-Null; Say ([IO.DriveInfo]::new('W').DriveFormat -eq 'NTFS') 'a made-up drive'
$env:KAIDO_HOME = 'W:\run\home'; md $env:KAIDO_HOME -Force | Out-Null
$r = cmd /c 'C:\mine\tests.exe --ignored --exact room_test::the_drive_agrees --nocapture 2>&1' | Out-String; Say ($r -match 'and nothing else') 'the drive agrees'; $r -split "`n" | Select-String 'length|still open|panicked|left|right|apart' | % { "     $_".TrimEnd() }
"$($script:bad) bad, and then how fast it is"
if (Test-Path C:\mine\tests-old.exe) { $env:KAIDO_HOME = 'C:\t\fast\home'; md $env:KAIDO_HOME -Force | Out-Null; $env:KAIDO_ROUNDS = '1'; $until = (Get-Date).AddSeconds(95); foreach ($i in 1..9) { if ((Get-Date) -gt $until) { break }; foreach ($x in 'tests-old', 'tests') { $r = cmd /c "C:\mine\$x.exe --ignored --exact room_test::how_fast_many_go --nocapture 2>&1" | Out-String; "     ${x}: " + (($r -split "`n" | Select-String 'round|panicked') -join ' ').Trim() } } }
