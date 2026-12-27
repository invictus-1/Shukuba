@echo off
rem Gives folders back to Windows' own Explorer. Works without Kaido, uses only what Windows brings along.
rem It takes out nothing but Kaido's own entries. Nothing of yours is touched.
setlocal
for %%K in ("Folder\shell\open" "Folder\shell\explore" "CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow") do (
  reg query "HKCU\Software\Classes\%%~K\command" /ve 2>nul | findstr /i /r /c:"\\kaid[^\\]*\.exe" >nul && reg delete "HKCU\Software\Classes\%%~K" /f >nul
)
for %%K in (Directory Drive) do (
  reg query "HKCU\Software\Classes\%%K\shell" /ve 2>nul | findstr /i /e /c:" kaido" >nul && reg delete "HKCU\Software\Classes\%%K\shell" /ve /f >nul
  reg query "HKCU\Software\Classes\%%K\shell\kaido\command" /ve 2>nul | findstr /i /r /c:"\\kaid[^\\]*\.exe" >nul && reg delete "HKCU\Software\Classes\%%K\shell\kaido" /f >nul
)
reg query "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v Kaido 2>nul | findstr /i /r /c:"\\kaid[^\\]*\.exe" >nul && reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v Kaido /f >nul
tasklist /fi "imagename eq explorer.exe" 2>nul | findstr /i "explorer.exe" >nul || start "" "%SystemRoot%\explorer.exe"
echo Folders open in Explorer again.
if not "%1"=="quiet" pause
