Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
Set-Location -LiteralPath $RepoRoot

function Assert-NodeModules {
    if (-not (Test-Path -LiteralPath (Join-Path $RepoRoot "node_modules"))) {
        Write-Host "[Cloud Pxl] node_modules not found. Run 'npm ci' in the project root first." -ForegroundColor Yellow
        exit 1
    }
}
