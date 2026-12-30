@echo off
REM SPDX-License-Identifier: GPL-3.0-or-later
REM Copyright (C) mtz and Contributors - Free Software (GNU GPLv3)
setlocal

set "REPO_ROOT=%~dp0..\.."
pushd "%REPO_ROOT%"

cargo build -p mtz-midi-tools --release --offline
if errorlevel 1 (
    popd
    exit /b %ERRORLEVEL%
)

if not exist "var\dist" mkdir "var\dist"
copy /Y "target\release\midi-repair.exe" "var\dist\midi-repair.exe" >nul
copy /Y "target\release\midi-transform.exe" "var\dist\midi-transform.exe" >nul
copy /Y "target\release\midi-probe.exe" "var\dist\midi-probe.exe" >nul
copy /Y "target\release\mtz_midi_tools.dll" "var\dist\mtz_midi_tools.dll" >nul

echo Built and staged var\dist\midi-repair.exe, midi-transform.exe, midi-probe.exe, and mtz_midi_tools.dll
popd
exit /b 0
