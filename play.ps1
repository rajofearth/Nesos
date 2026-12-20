param([switch]$Smoke, [switch]$Release)
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    $env:WGPU_BACKEND = 'vulkan'
    $flags = @('run','--locked','--target','aarch64-pc-windows-msvc')
    if ($Release) { $flags += '--release' }
    if ($Smoke) { $flags += @('--','--smoke') }
    cargo @flags
    if ($LASTEXITCODE -ne 0) { throw "Nesos exited with code $LASTEXITCODE" }
} finally {
    Pop-Location
}
