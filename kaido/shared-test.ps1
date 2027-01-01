# How long a folder with many files that have several names takes, before and after a change. Only in the throwaway Windows, with C:\mine\tests-old.exe from before it.
if ($env:USERNAME -ne 'WDAGUtilityAccount') { "only in the throwaway Windows"; exit 1 }
$env:KAIDO_HOME = 'C:\t\home'; md C:\t\home -Force | Out-Null
$env:KAIDO_LOOK = 'C:\Windows'; $env:KAIDO_HANDS = '16,16,16'; foreach ($x in 'tests', 'tests-old', 'tests') { if (Test-Path "C:\mine\$x.exe") { "--- ${x}: C:\Windows"; cmd /c "C:\mine\$x.exe --ignored --exact shots::a_whole_drive --nocapture 2>&1" | Select-String 'hands|panicked' | ForEach-Object { "$_" } } }
