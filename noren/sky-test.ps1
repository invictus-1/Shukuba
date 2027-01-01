# A click on the weather opens Tenki: where Windows' list of programs says it is, and also when its entry there is gone. Only in the throwaway Windows, the weather and Tenki are made up.
. C:\mine\test-tools.ps1
$x = 'C:\t\Noren.exe'; Get-Process Noren, tenki -EA 0 | Stop-Process -Force; Start-Sleep 1; Copy-Item C:\mine\noren.exe $x -Force; $env:NOREN_HOME = 'C:\t\homesky'; md $env:NOREN_HOME -Force | Out-Null; $env:NOREN_LOG = 'C:\t\sky.log'; $env:NOREN_SKY = 'C:\t\sky.json'
[IO.File]::WriteAllText($env:NOREN_SKY, '{"current":{"temperature_2m":4.2,"weather_code":61,"is_day":1}}')
[IO.File]::WriteAllText("$env:NOREN_HOME\set.txt", "key=0`nbutton=0`nfiles=0`nlanguage=en`nweather=1`n"); [IO.File]::WriteAllText("$env:NOREN_HOME\weather.txt", "Lantern Bay`t-105`t7`n")
# It writes down where it was started from.
[IO.File]::WriteAllText('C:\t\tenki.cs', 'using System.IO; using System.Windows.Forms; static class T { static void Main() { File.WriteAllText(@"C:\t\opened.txt", Application.ExecutablePath); Application.Run(new Form { Text = "Made up Tenki", Width = 400, Height = 260 }); } }')
$usual = "$env:LOCALAPPDATA\Tenki"; $other = 'C:\t\elsewhere'; md $usual, $other -Force | Out-Null
& "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe /out:C:\t\tenki.exe C:\t\tenki.cs | Out-Host; Copy-Item C:\t\tenki.exe $usual; Copy-Item C:\t\tenki.exe $other
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Tenki'
Start-Process $x '--bar'; $q = [Windows.Forms.Screen]::PrimaryScreen.Bounds
function Wide { $A::RootElement.FindAll([Windows.Automation.TreeScope]::Children, [Windows.Automation.Condition]::TrueCondition) | ? { $_.Current.ClassName -like 'NorenBar-*' -and $_.Current.BoundingRectangle.Width -gt $q.Width / 2 } | Select-Object -First 1 }
Say (Until { Wide } 15) 'our taskbar is there'; $script:h = [IntPtr](Wide).Current.NativeWindowHandle; $e = Named 'Lantern Bay*' 80; Say ($null -ne $e) "the weather is on it: $($e.Current.Name)"; Shot 'sky 1'
function Opens($want, $t) { Remove-Item C:\t\opened.txt -EA 0; Click 'Lantern Bay*'; $ok = Until { Test-Path C:\t\opened.txt } 5; Start-Sleep -Milliseconds 400; $got = "$(Get-Content C:\t\opened.txt -EA 0)"; $f = Until { $p = Get-Process tenki -EA 0; $p -and [K]::GetForegroundWindow() -eq $p.MainWindowHandle } 3; Say ($ok -and $got -eq "$want\tenki.exe" -and $f) "$t (opened $got, in front: $f)"; Shot "sky $($t.Substring(0, 14))"; Get-Process tenki -EA 0 | Stop-Process -Force; Start-Sleep -Milliseconds 500 }
New-Item $key -Force | Out-Null; Set-ItemProperty $key InstallLocation $other
Opens $other 'with its entry it opens from where that says'
Set-ItemProperty $key InstallLocation 'C:\t\nowhere'; Opens $usual 'an entry that leads nowhere: it opens from its own folder'
Remove-Item $key -Recurse; Opens $usual 'without an entry it opens from its own folder'
Remove-Item "$usual\tenki.exe"; Remove-Item C:\t\opened.txt -EA 0; Click 'Lantern Bay*'; Start-Sleep 1; Say (!(Test-Path C:\t\opened.txt) -and (Get-Process Noren -EA 0)) 'no Tenki at all: nothing opens, and our taskbar stays'
(Start-Process cmd '/c ""C:\t\Back to Windows.cmd" quiet"' -WindowStyle Hidden -PassThru).WaitForExit(20000) | Out-Null; $env:NOREN_SKY = $null; "$script:bad bad"
