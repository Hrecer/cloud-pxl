. "$PSScriptRoot\common.ps1"
Assert-NodeModules

Write-Host "[Cloud Pxl] building release..."
& npm run app:build
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$exe = Join-Path $RepoRoot "target\release\cloud-pxl.exe"
if (Test-Path -LiteralPath $exe) {
    Write-Host "[Cloud Pxl] built: $exe"
}
