$ErrorActionPreference='Stop'
@('vintage_radio_transceiver','medical_box','metal_toolbox','wooden_military_crate') | ForEach-Object -Parallel {
$name=$_; $ua='Nesos/1.0 (github.com/rajofearth/Nesos)'
$d="$PWD/target/props/$name"
New-Item -Type Directory -Force "$d/textures" | Out-Null
$f=(Invoke-RestMethod "https://api.polyhaven.com/files/$name" -UserAgent $ua).gltf.'1k'.gltf
foreach ($item in $f.include.PSObject.Properties) {Invoke-WebRequest $item.Value.url -UserAgent $ua -OutFile "$d/$($item.Name)" -RetryIntervalSec 2 -MaximumRetryCount 2}
Invoke-WebRequest $f.url -UserAgent $ua -OutFile "$d/$name.gltf"
$name
}
