$ErrorActionPreference="Stop"
$d="target/pinnace"
New-Item -Force -ItemType Directory "$d/textures" | Out-Null
$f=(Invoke-RestMethod https://api.polyhaven.com/files/ship_pinnace -UserAgent Nesos).gltf.'1k'.gltf
Invoke-WebRequest $f.url -OutFile "$d/vessel.gltf"
$f.include.PSObject.Properties | ForEach-Object -ThrottleLimit 6 -Parallel {
 Invoke-WebRequest $_.Value.url -OutFile "$using:d/$($_.Name)" -MaximumRetryCount 2 -RetryIntervalSec 2
}
