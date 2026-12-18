. "$PSScriptRoot\common.ps1"
Assert-NodeModules

Write-Host "[Cloud Pxl] typecheck and frontend tests..."
& npm run verify
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "[Cloud Pxl] Rust workspace tests..."
& cargo test --workspace
exit $LASTEXITCODE
