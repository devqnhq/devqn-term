# Packs a built devqn-term.exe as an MSIX for the Microsoft Store. The Store signs it, so it is not signed here.
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'
$root = Resolve-Path "$PSScriptRoot\..\.."
$version = (Get-Content "$root\package.json" -Raw | ConvertFrom-Json).version
$built = (Get-Item $Exe).VersionInfo.FileVersion
if ($built -ne $version) { throw "The program is version $built, package.json says $version" }
$sdk = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\makeappx.exe" | Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
if (-not $sdk) { throw 'The Windows SDK is missing' }
function Invoke-Tool($name) {
  & (Join-Path $sdk.DirectoryName $name) @args | Out-Host
  if ($LASTEXITCODE) { throw "$name failed" }
}

$dir = Join-Path ([IO.Path]::GetTempPath()) "devqn-msix-$([guid]::NewGuid())"
$cfg = "$dir.xml"
New-Item -ItemType Directory "$dir\icons" | Out-Null
try {
  Copy-Item $Exe "$dir\devqn-term.exe"
  $icons = "$root\src-tauri\icons"
  Copy-Item "$icons\StoreLogo.png", "$icons\Square150x150Logo.png", "$icons\Square44x44Logo.png" "$dir\icons"
  # The taskbar and the Start menu take these. Without them Windows draws a coloured square behind the icon
  foreach ($i in @(30, 'Square30x30Logo'), @(32, '32x32'), @(64, '64x64'), @(256, '128x128@2x')) {
    Copy-Item "$icons\$($i[1]).png" "$dir\icons\Square44x44Logo.targetsize-$($i[0])_altform-unplated.png"
  }
  # The Store wants the last of the four numbers to be 0
  (Get-Content "$PSScriptRoot\AppxManifest.xml" -Raw).Replace('Version="0.0.0.0"', "Version=`"$version.0`"") |
    Set-Content -Encoding utf8 "$dir\AppxManifest.xml"
  Invoke-Tool makepri.exe createconfig /cf $cfg /dq en-US /o
  Invoke-Tool makepri.exe new /pr $dir /cf $cfg /of "$dir\resources.pri" /o
  Invoke-Tool makeappx.exe pack /d $dir /p $Out /o
} finally {
  Remove-Item -Recurse -Force $dir, $cfg -ErrorAction SilentlyContinue
}
