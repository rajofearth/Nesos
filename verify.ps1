param([switch]$Release)
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    cargo test --locked --target aarch64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'Terrain checks failed' }
    $start = [DateTime]::UtcNow
    & .\play.ps1 -Smoke -Release:$Release
    $capture = Get-Item capture.png
    if ($capture.LastWriteTimeUtc -lt $start) { throw 'No fresh frame was captured' }
    $log = Get-ChildItem logs -Recurse -Filter 'session.log' | Sort-Object LastWriteTimeUtc -Descending | Select-Object -First 1
    if ($log.LastWriteTimeUtc -lt $start) { throw 'Session log missing' }
    $sample = Get-Content -LiteralPath $log.FullName | Where-Object { $_ -match '^t=' } | Select-Object -Last 1
    if ($sample -notmatch 'Trunks in view cone \d+ / [1-9]\d*' -or $sample -notmatch 'visible [1-9]\d*' -or $sample -notmatch 'audio sinks 3') {
        throw 'Expected visible meshes, trees and one active audio sink'
    }
    Write-Output ($sample -split ' visible=')[0]
} finally {
    Pop-Location
}
