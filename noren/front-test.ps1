# Who is in front when the settings are asked for, step by step, for the version before and this one. Only in the throwaway Windows.
. C:\mine\test-tools.ps1
function At($what) { $p = (Get-Process -Id ([K]::Of()) -EA 0).Name; "     ${what}: $([K]::Front()) of $p" }
At 'as it was left'
foreach ($v in 'before', 'noren') { foreach ($n in 1, 2) {
    Get-Process Noren -EA 0 | Stop-Process -Force; Start-Sleep 1; At "$v $n, nothing runs"; Copy-Item "C:\mine\$v.exe" C:\t\Noren.exe -Force
    $env:NOREN_HOME = "C:\t\homefront$v$n"; md $env:NOREN_HOME -Force | Out-Null; $env:NOREN_LOG = "C:\t\front$v$n.log"; [IO.File]::WriteAllText("$env:NOREN_HOME\set.txt", "key=1`nbutton=1`nfiles=0`ncolours=Sumi`nlanguage=en`n")
    Start-Process C:\t\Noren.exe '--quiet'; foreach ($i in 1..5) { Start-Sleep 1; At "$v $n, $i s after the quiet start" }
    Start-Process C:\t\Noren.exe '--settings'; foreach ($ms in 300, 700, 1000) { Start-Sleep -Milliseconds $ms; At "$v $n, settings asked for" }
    Say ([K]::Front() -like 'Noren-*') "$v ${n}: the settings are in front"; Shot "front $v $n"; Get-Content $env:NOREN_LOG -EA 0 | Select-Object -Last 14 | % { "       $_" }; Key 0x1b; Start-Sleep 1; At "$v $n, after Esc"
} }
Get-Process Noren -EA 0 | Stop-Process -Force; "$script:bad bad"
