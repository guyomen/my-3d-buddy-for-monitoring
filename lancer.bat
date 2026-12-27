@echo off
rem Lance la vigie. uv installe Python et les dependances au premier lancement.
cd /d "%~dp0"
where uv >nul 2>&1
if errorlevel 1 (
  echo uv n'est pas installe : winget install astral-sh.uv
  pause
  exit /b 1
)
uv run vigie
if errorlevel 1 pause
