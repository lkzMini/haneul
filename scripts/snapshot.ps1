<#
.SYNOPSIS
Saves the exact current state of everything Smooth can change, plus the personalization and accent colour values.

.DESCRIPTION
Changes nothing in the system: it only reads, and writes one new folder below snapshots\. An existing snapshot is never
overwritten. What is covered, and what is not, is in docs\SYSTEM-CHANGES.md.

A snapshot is private: it holds copies of the wallpaper and of the data folder of Smooth. snapshots\ is in .gitignore.

.EXAMPLE
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\snapshot.ps1
#>
[CmdletBinding()]
param(
    # The name of the new folder. The time of now unless given.
    [string]$Name = [DateTime]::Now.ToString('yyyyMMdd-HHmmss'),
    # Where snapshots are kept. The folder snapshots of this project unless given.
    [string]$Root,
    # For test-roundtrip.ps1: look at the scratch key HKCU\Software\HaneulTest and at nothing else.
    [switch]$ScratchTest,
    # For test-files.ps1: look at this folder of the test and at nothing else.
    [string]$ScratchFolder
)
trap { [Console]::Error.WriteLine("snapshot: $_"); exit 1 }
. (Join-Path $PSScriptRoot 'lib\state.ps1')

# Not as a default above: Windows PowerShell does not know $PSScriptRoot there yet.
if (-not $Root) { $Root = Join-Path (Split-Path -Parent $PSScriptRoot) 'snapshots' }

if ($ScratchTest) {
    $set = 'scratch'
    $scopes = @(Get-ScratchScopes)
} elseif ($ScratchFolder) {
    $set = 'scratch-files'
    $scopes = @(Get-ScratchFileScopes $ScratchFolder)
} else {
    Assert-NotRunning
    $set = 'real'
    $scopes = @(Get-RealScopes)
}
$state = Get-State $scopes
if ($state.live.ContainsKey('taskbar.windows') -and $state.live['taskbar.windows'] -ne 'normal') {
    throw 'The Windows taskbar is hidden right now. A snapshot of that would be of no use.'
}
$to = Save-Snapshot $Root $Name $set $scopes $state
"Saved $to"
"  $($state.values.Count) registry values, $($state.files.Count) files, $($state.live.Count) live settings; $($state.absent.Count) registry keys noted as absent"
exit 0
