[CmdletBinding()]
param([string]$SkillsPath)
$ErrorActionPreference = 'Stop'
if (!$SkillsPath) {
    $homeDir = if ($env:CODEX_HOME) { $env:CODEX_HOME } else { Join-Path $HOME '.codex' }
    $SkillsPath = Join-Path $homeDir 'skills'
}
$exe = Join-Path $PSScriptRoot 'unitypilot.exe'
if (!(Test-Path -LiteralPath $exe)) { $exe = Join-Path $PSScriptRoot 'dist\UnityPilot-win-x64\unitypilot.exe' }
$exe = (Resolve-Path -LiteralPath $exe).Path
if ($exe.Contains("'") -or $exe.Contains([char]96)) {throw 'Use a path without apostrophes or backticks.'}
$target = Join-Path $SkillsPath 'unitypilot'
$source = Join-Path $PSScriptRoot 'skills\unitypilot'
if (Test-Path -LiteralPath $target) {
    if (![IO.File]::Exists((Join-Path $target '.unitypilot-install'))) {throw "Existing custom skill at $target. Refusing to overwrite it."}
}
[IO.Directory]::CreateDirectory($target) | Out-Null
foreach($rel in @('SKILL.md','agents\openai.yaml','references\runtime.md')) {
    $file = Join-Path $target $rel
    [IO.Directory]::CreateDirectory((Split-Path -Parent $file)) | Out-Null
    $content = [IO.File]::ReadAllText((Join-Path $source $rel))
    if ($rel -eq 'SKILL.md') { $content = $content.Replace("'unitypilot.exe'", "'$exe'") }
    [IO.File]::WriteAllText($file,$content,[Text.UTF8Encoding]::new($false))
}
[IO.File]::WriteAllText((Join-Path $target '.unitypilot-install'),$exe)
Write-Output "Installed $target for $exe"
