param([switch]$Smoke, [switch]$Release, [switch]$ShadersOnly)
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    $env:WGPU_BACKEND = 'vulkan'
    $flags = @('run','--bin','nesos','--locked','--target','aarch64-pc-windows-msvc')
    if ($Release) { $flags += '--release' }
    if ($Smoke) { $flags += @('--','--smoke') }
    if ($ShadersOnly) {
        $exe = Join-Path $PSScriptRoot '../../target/aarch64-pc-windows-msvc/release/nesos.exe'
        if (!(Test-Path $exe)) { throw 'Build the ARM64 release first.' }
        $previousRoot = $env:BEVY_ASSET_ROOT
        try {
            $env:BEVY_ASSET_ROOT = $PSScriptRoot
            if ($Smoke) { & $exe --smoke } else { & $exe }
        } finally { $env:BEVY_ASSET_ROOT = $previousRoot }
    } else { cargo @flags }
    if ($LASTEXITCODE -ne 0) { throw "Nesos exited with code $LASTEXITCODE" }
} finally {
    Pop-Location
}
