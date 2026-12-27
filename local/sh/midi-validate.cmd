@echo off
REM SPDX-License-Identifier: GPL-3.0-or-later
REM Copyright (C) mtz and Contributors ? Free Software (GNU GPLv3)
setlocal

set "REPO_ROOT=%~dp0..\.."
set "BIN="

if defined MTZ_MIDI_VALIDATE_BIN if exist "%MTZ_MIDI_VALIDATE_BIN%" set "BIN=%MTZ_MIDI_VALIDATE_BIN%"
if not defined BIN if exist "%REPO_ROOT%\var\dist\midi-validate.exe" set "BIN=%REPO_ROOT%\var\dist\midi-validate.exe"
if not defined BIN if exist "%REPO_ROOT%\target\release\midi-validate.exe" set "BIN=%REPO_ROOT%\target\release\midi-validate.exe"
if not defined BIN if exist "%REPO_ROOT%\target\debug\midi-validate.exe" set "BIN=%REPO_ROOT%\target\debug\midi-validate.exe"

if not defined BIN (
    echo error: midi-validate.exe not found. Run: local\sh\build-midi-validate.cmd 1>&2
    exit /b 3
)

"%BIN%" %*
exit /b %ERRORLEVEL%
