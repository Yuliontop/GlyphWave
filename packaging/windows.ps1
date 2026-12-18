param([string]$Wix = "$env:WIX\bin", [string]$Target = "target")
$ErrorActionPreference = 'Stop'
$bin = Get-Item -LiteralPath "$Target/release/glyphwave.exe"
$version = $bin.VersionInfo.ProductVersion
if ($version -notmatch '^\d+\.\d+\.\d+$') { throw "Invalid release version $version" }
$out = New-Item -ItemType Directory -Force -Path "$Target/bundle"
$base = Join-Path $out.FullName "GlyphWave-$version-windows-x64"
& "$Wix/candle.exe" -nologo "-dVersion=$version" "-dBinary=$($bin.FullName)" -out "$base.wixobj" packaging/windows.wxs
if ($LASTEXITCODE) { throw 'WiX compilation failed' }
& "$Wix/light.exe" -nologo -sval -out "$base.msi" "$base.wixobj"
if ($LASTEXITCODE) { throw 'WiX link failed' }
Compress-Archive -Force -LiteralPath $bin.FullName, 'assets/fonts/OFL.txt', 'assets/figlet/LICENSES.md' -DestinationPath "$base.zip"
Get-FileHash "$base.msi","$base.zip"
