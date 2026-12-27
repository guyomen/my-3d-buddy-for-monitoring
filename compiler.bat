@echo off
rem Compile la version de bureau et la copie ici : Vigie.exe. Il faut Rust et les outils C++ de Microsoft (voir README.md).
cd /d "%~dp0bureau"
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
cargo build --release
if errorlevel 1 goto echec
copy /y target\release\vigie.exe ..\Vigie.exe >nul
if errorlevel 1 (
  echo Vigie.exe est en cours d'utilisation : clic droit sur le personnage, Quitter, puis relancez ce fichier.
  goto echec
)
echo Vigie.exe est pret.
exit /b 0
:echec
pause
exit /b 1
