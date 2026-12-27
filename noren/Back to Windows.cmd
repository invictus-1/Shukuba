@echo off
rem Takes Noren away with Windows' own tools only. Nothing else is touched. Noren itself stays where it is and can be started again.
"%SystemRoot%\System32\taskkill.exe" /F /IM Noren.exe >nul 2>&1
"%SystemRoot%\System32\reg.exe" delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v Noren /f >nul 2>&1
"%SystemRoot%\System32\tasklist.exe" /FI "IMAGENAME eq explorer.exe" 2>nul | "%SystemRoot%\System32\find.exe" /I "explorer.exe" >nul || start "" "%SystemRoot%\explorer.exe"
echo Done. The Windows key opens Windows' own menu again.
if not "%1"=="quiet" pause
