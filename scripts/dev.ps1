. "$PSScriptRoot\common.ps1"
Assert-NodeModules

if (Get-Command sccache -ErrorAction SilentlyContinue) {
    $env:RUSTC_WRAPPER = "sccache"
    Write-Host "[Cloud Pxl] sccache enabled"
}

Write-Host "[Cloud Pxl] starting dev mode..."
& npm run app:dev
exit $LASTEXITCODE
