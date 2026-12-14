[CmdletBinding()]
param([switch]$DryRun, [switch]$Deep)
$ErrorActionPreference = 'Stop'
$options = @()
if ($DryRun) { $options += '--dry-run' }
if ($Deep) { $options += '--deep' }
& python -B "$PSScriptRoot\..\tests\workspace.py" @options
if ($LASTEXITCODE) { throw 'Workspace cleanup failed' }
