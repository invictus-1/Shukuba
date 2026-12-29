@echo off
rem Takes Noren away with Windows' own tools only. Nothing else is touched. Noren itself stays where it is and can be started again.
"%SystemRoot%\System32\taskkill.exe" /F /IM Noren.exe >nul 2>&1
"%SystemRoot%\System32\reg.exe" delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v Noren /f >nul 2>&1
"%SystemRoot%\System32\schtasks.exe" /delete /tn Noren /f >nul 2>&1
for /f "tokens=2 delims=," %%s in ('"%SystemRoot%\System32\whoami.exe" /user /fo csv /nh') do "%SystemRoot%\System32\schtasks.exe" /delete /tn "Noren %%~s" /f >nul 2>&1
"%SystemRoot%\System32\tasklist.exe" /FI "IMAGENAME eq explorer.exe" 2>nul | "%SystemRoot%\System32\find.exe" /I "explorer.exe" >nul || start "" "%SystemRoot%\explorer.exe"
rem Noren's own taskbar was there: then Windows' own is still hidden, and only a new start of Explorer brings it back. Open folders close with it.
set "H=%LOCALAPPDATA%\Noren"
if defined NOREN_HOME set "H=%NOREN_HOME%"
if not exist "%H%\bar hidden.txt" goto done
del "%H%\bar hidden.txt" "%H%\bar on.txt" >nul 2>&1
"%SystemRoot%\System32\taskkill.exe" /F /IM explorer.exe >nul 2>&1
"%SystemRoot%\System32\ping.exe" -n 4 127.0.0.1 >nul
"%SystemRoot%\System32\tasklist.exe" /FI "IMAGENAME eq explorer.exe" 2>nul | "%SystemRoot%\System32\find.exe" /I "explorer.exe" >nul || start "" "%SystemRoot%\explorer.exe"
:done
echo Done. The Windows key opens Windows' own menu again.
if not "%1"=="quiet" pause
