# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) mtz & Contributors — Free Software (GNU GPLv3)

[CmdletBinding(PositionalBinding = $false)]
param(
    [switch]$AsObject,
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$RemainingArgs
)

$ErrorActionPreference = 'Stop'
$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot '..\..')
$Candidates = @(
    $env:MTZ_MIDI_VALIDATE_BIN,
    (Join-Path $RepoRoot 'var\dist\midi-validate.exe'),
    (Join-Path $RepoRoot 'target\release\midi-validate.exe'),
    (Join-Path $RepoRoot 'target\debug\midi-validate.exe')
) | Where-Object { $_ -and (Test-Path $_ -PathType Leaf) }

if (-not $Candidates) {
    Write-Error "midi-validate.exe not found. Run: .\local\sh\build-midi-validate.cmd"
    exit 3
}

$Bin = $Candidates[0]
$Forward = @()
if ($RemainingArgs) {
    $Forward += $RemainingArgs
}

if ($AsObject) {
    if ($Forward -notcontains '--json') {
        $Forward += '--json'
    }
    $Out = & $Bin @Forward
    $Code = $LASTEXITCODE
    if ($Out) {
        $Out | ConvertFrom-Json
    }
    exit $Code
}

& $Bin @Forward
exit $LASTEXITCODE
