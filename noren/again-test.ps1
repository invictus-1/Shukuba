# A program that isn't pinned is opened, closed and opened again: it must wear its picture each time. For the version before and this one. Only in the throwaway Windows.
. C:\mine\test-tools.ps1
Get-Process Noren, plain, charmap -EA 0 | Stop-Process -Force; Start-Sleep 1; $env:NOREN_HOME = 'C:\t\homeagain'; md $env:NOREN_HOME -Force | Out-Null; [IO.File]::WriteAllText("$env:NOREN_HOME\set.txt", "key=0`nbutton=0`nfiles=0`n")
foreach ($v in 'before', 'noren') { $env:NOREN_LOG = "C:\t\again $v.log"
    Get-Process Noren -EA 0 | Stop-Process -Force; Start-Sleep 1; Copy-Item "C:\mine\$v.exe" C:\t\Noren.exe -Force; Start-Process C:\t\Noren.exe '--bar'; Start-Sleep 6
    $n = @(); foreach ($i in 1..3) { $was = @(Get-Content $env:NOREN_LOG | ? { $_ -match '^bar pictures' }).Count; Start-Process charmap.exe; Start-Sleep 3; Shot "again $v $i"; $n += @(Get-Content $env:NOREN_LOG | ? { $_ -match '^bar pictures' }).Count - $was; Get-Process charmap -EA 0 | Stop-Process -Force; Start-Sleep 2 }
    if ($v -eq 'noren') { Say (($n | ? { $_ -lt 1 }).Count -eq 0) "its picture was fetched each time: $n" } else { "     before: fetched $n" }
}
Get-Process Noren -EA 0 | Stop-Process -Force; "$script:bad bad"
