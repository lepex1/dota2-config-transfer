$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$version = [regex]::Match(
    (Get-Content (Join-Path $root 'Cargo.toml') -Raw),
    '(?m)^version\s*=\s*"([^"]+)"'
).Groups[1].Value
if (-not $version) { throw 'No package version in Cargo.toml' }

$output = Join-Path $root 'target\package'
$staging = Join-Path $output 'staging'
New-Item -ItemType Directory -Force $staging | Out-Null
$exe = Join-Path $staging 'dota2-config-transfer.exe'
$license = Join-Path $staging 'LICENSE.txt'
$fontLicense = Join-Path $staging 'Material-Icons-LICENSE.txt'
Copy-Item -LiteralPath (Join-Path $root 'target\release\dota2-config-transfer.exe') -Destination $exe
Copy-Item -LiteralPath (Join-Path $root 'LICENSE') -Destination $license
Copy-Item -LiteralPath (Join-Path $root 'assets\material-icons\LICENSE') -Destination $fontLicense

$name = "dota2-config-transfer-$version-windows-x64.zip"
$zip = Join-Path $output $name
Compress-Archive -LiteralPath $exe, $license, $fontLicense -DestinationPath $zip -Force
$hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
Set-Content -LiteralPath "$zip.sha256" -Value "$hash  $name" -Encoding ASCII
Write-Output $zip, "$zip.sha256"
