<#
.SYNOPSIS
Install the Revayat Comic skill with staged promotion, backups and explicit recovery.
.DESCRIPTION
Invokes the pure-Rust revayat-comic CLI binary (no Python required).
Set REVAYAT_BIN to override binary discovery.
#>
[CmdletBinding()]
param(
    [ValidateSet('claude','kiro','codex','cursor','cline','hermes','opencode','antigravity',
                 'copilot','vscode','gemini','pi','openclaw','nanobot','devin','muse',
                 'vibe','kimi','trae','grok','droid','qwen','all')]
    [string] $Agent = 'all',
    [ValidateSet('user','project')]
    [string] $Scope = 'user',
    [string] $Path = (Get-Location).Path,
    [switch] $Force,
    [switch] $Recover
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$repoRoot = Split-Path -Parent $PSScriptRoot
$candidates = @()
if ($env:REVAYAT_BIN) {
    if (-not (Test-Path -LiteralPath $env:REVAYAT_BIN -PathType Leaf)) {
        [Console]::Error.WriteLine('REVAYAT_BIN must point to an existing executable.')
        exit 1
    }
    $candidates += (Resolve-Path -LiteralPath $env:REVAYAT_BIN).ProviderPath
} else {
    $candidates += (Join-Path $repoRoot 'bin\revayat-comic.exe')
    $onPath = Get-Command revayat-comic -CommandType Application -ErrorAction SilentlyContinue
    if ($onPath) { $candidates += $onPath.Path }
}

$binary = $candidates | Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Leaf) } | Select-Object -First 1
if (-not $binary) {
    [Console]::Error.WriteLine('{0} [ERROR] [installer] revayat-comic.exe not found; place the signed release in bin/, add it to PATH, or set REVAYAT_BIN.' -f [DateTime]::UtcNow.ToString('o'))
    exit 1
}

$base = if ($Scope -eq 'user' -and -not $PSBoundParameters.ContainsKey('Path')) { $HOME } else { $Path }
$arguments = @('install', '--repo', $repoRoot, '--agent', $Agent, '--base', $base)
if ($Scope -eq 'user') { $arguments += '--user-scope' }
if ($Force) { $arguments += '--force' }
if ($Recover) { $arguments += '--recover' }
& $binary @arguments
exit $LASTEXITCODE
