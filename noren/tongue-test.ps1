# The sign for the language of typing: there with two languages, changes at once, and a click on A or あ turns typing. Only in the throwaway Windows.
. C:\mine\test-tools.ps1
Get-Process Noren, typing -EA 0 | Stop-Process -Force; Start-Sleep 1; $env:NOREN_HOME = 'C:\t\hometongue'; md $env:NOREN_HOME -Force | Out-Null; $env:NOREN_LOG = 'C:\t\tongue.log'; [IO.File]::WriteAllText("$env:NOREN_HOME\set.txt", "key=0`nbutton=0`nfiles=0`n"); Copy-Item C:\mine\noren.exe C:\t\Noren.exe -Force
[IO.File]::WriteAllText('C:\t\typing.cs', @'
using System; using System.IO; using System.Windows.Forms;
static class M { [STAThread] static void Main(string[] a) { var f = new Form { Text = "Typing", Width = 500, Height = 200, StartPosition = FormStartPosition.Manual, Left = 200, Top = 200, TopMost = true }; var b = new TextBox { Dock = DockStyle.Fill, Multiline = true, ImeMode = ImeMode.NoControl }; f.Controls.Add(b); string was = null;
 var t = new Timer { Interval = 150 }; t.Tick += (x, y) => { string n = InputLanguage.CurrentInputLanguage.Culture.Name + "|" + b.Text; if (n != was) { was = n; File.AppendAllText(a[0], n + "\r\n"); } }; t.Start(); Application.Run(f); } }
'@)
& "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe /out:C:\t\typing.exe /r:System.Windows.Forms.dll,System.Drawing.dll C:\t\typing.cs
$q = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $ym = $q.Bottom - 30; $z = [UIntPtr]::Zero
function Tap($x, $y) { [K]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 200; [K]::mouse_event(2, 0, 0, 0, $z); Start-Sleep -Milliseconds 40; [K]::mouse_event(4, 0, 0, 0, $z); Start-Sleep -Milliseconds 900 }
function At($n) { [int](((Get-Content $env:NOREN_LOG | ? { $_ -match '^tongue at' } | Select-Object -Last 1) -split "`t")[$n]) }; function Is { $l = (Get-Content $env:NOREN_LOG | ? { $_ -match "^tongue`t" } | Select-Object -Last 1) -split "`t"; "$($l[1])$(if ($l[2] -gt 0) { [char][int]$l[2] })" }
"languages before: $((Get-WinUserLanguageList | % { $_.LanguageTag + ' ' + ($_.InputMethodTips -join ',') }) -join '; ')"
Start-Process C:\t\Noren.exe '--bar'; Start-Sleep 5; Shot 'tongue 0 as it is'; Say ((At 1) -gt 0 -or @(Get-WinUserLanguageList).Count -lt 2) "right after the start: $(At 1), nobody has the keyboard yet"
$l = New-WinUserLanguageList en-US; $l.Add('ja-JP'); Set-WinUserLanguageList $l -Force; Start-Sleep 3; "languages now: $((Get-WinUserLanguageList | % { $_.LanguageTag + ' ' + ($_.InputMethodTips -join ',') }) -join '; ')"
Start-Process C:\t\typing.exe C:\t\typing.log; Start-Sleep 3; Tap 400 300; Start-Sleep 3; Say ((At 1) -gt 0 -and (Is) -eq '1033') "two languages: the sign is there: $(Is)"; Shot 'tongue 1 english'
if ((At 1) -gt 0) { Tap (At 1) $ym; Say (Until { (Is) -like '1041*' } 3) "a click changes the language: $(Is), after $script:took ms"; Shot 'tongue 2 japanese'
    if ((At 2) -gt 0) { $a = Is; Tap (At 2) $ym; $b = Is; Say ($a -ne $b) "a click turns it: $a, $b"; Shot 'tongue 3 turned'; if ($b -notlike "*$([char]0x3042)") { Tap (At 2) $ym }; Say ((Is) -like "*$([char]0x3042)") "Japanese now: $(Is)"; Key 0x4b; Key 0x41; Key 0x0d; Start-Sleep 1; $t = (Get-Content C:\t\typing.log -Encoding UTF8 | Select-Object -Last 1); Say ($t -like "*$([char]0x304b)*") "typed ka: $t"; Tap (At 2) $ym; Key 0x4b; Key 0x41; Start-Sleep 1; $t = (Get-Content C:\t\typing.log -Encoding UTF8 | Select-Object -Last 1); Say ($t -like '*ka') "and as letters: $t"
        # By keyboard, as people do it: the key beside the 1 turns it on a Japanese keyboard, Alt with it on others.
        $a = Is; Key 0xc0 0x12; Say (Until { (Is) -ne $a } 2) "by keyboard: $a, $(Is), after $script:took ms" } else { '     no A or あ here' } }
Get-Content $env:NOREN_LOG | ? { $_ -match "^tongue`t" } | Select-Object -Last 12; Get-Process Noren, typing -EA 0 | Stop-Process -Force; "$script:bad bad"
