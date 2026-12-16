$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$stageDir = Join-Path $repoRoot "dist-release\msix-stage"
$assetsDir = Join-Path $stageDir "Assets"
$exePath = Join-Path $repoRoot "src-tauri\target\release\wheel.exe"
$outMsix = Join-Path $repoRoot "dist-release\PowerWheel_1.2.0_x64.msix"

$makeAppx = Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\bin" -Recurse -Filter "makeappx.exe" -ErrorAction SilentlyContinue |
  Where-Object { $_.FullName -match "\\x64\\makeappx\.exe$" } |
  Sort-Object FullName -Descending |
  Select-Object -First 1

if (-not $makeAppx) {
  throw "makeappx.exe (Windows 10/11 SDK) not found."
}

if (Test-Path $stageDir) { Remove-Item $stageDir -Recurse -Force }
New-Item -ItemType Directory -Force -Path $assetsDir | Out-Null

Copy-Item (Join-Path $PSScriptRoot "AppxManifest.xml") (Join-Path $stageDir "AppxManifest.xml") -Force
Copy-Item $exePath (Join-Path $stageDir "wheel.exe") -Force
Copy-Item (Join-Path $repoRoot "src-tauri\icons\StoreLogo.png") (Join-Path $assetsDir "StoreLogo.png") -Force
Copy-Item (Join-Path $repoRoot "src-tauri\icons\Square150x150Logo.png") (Join-Path $assetsDir "Square150x150Logo.png") -Force
Copy-Item (Join-Path $repoRoot "src-tauri\icons\Square44x44Logo.png") (Join-Path $assetsDir "Square44x44Logo.png") -Force
# High-DPI / Start Search unplated assets so Windows 11 never upscales 44x44
Copy-Item (Join-Path $repoRoot "src-tauri\icons\Square310x310Logo.png") (Join-Path $assetsDir "Square150x150Logo.scale-200.png") -Force
Copy-Item (Join-Path $repoRoot "src-tauri\icons\Square310x310Logo.png") (Join-Path $assetsDir "Square44x44Logo.targetsize-256_altform-unplated.png") -Force
Copy-Item (Join-Path $repoRoot "src-tauri\icons\Square310x310Logo.png") (Join-Path $assetsDir "Square44x44Logo.scale-200.png") -Force

if (Test-Path $outMsix) { Remove-Item $outMsix -Force }
& $makeAppx.FullName pack /d $stageDir /p $outMsix /o
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Remove-Item $stageDir -Recurse -Force
Get-Item $outMsix | Select-Object Name, Length
