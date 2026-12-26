param(
  [switch]$SkipInstall,
  [switch]$SkipTests,
  [switch]$Sign,
  [string]$OutDir = "release"
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Push-Location -LiteralPath $root
try {
  $package = Get-Content -LiteralPath "package.json" -Raw | ConvertFrom-Json
  $version = [string]$package.version
  if ([string]::IsNullOrWhiteSpace($version)) { throw "package.json version is empty" }

  if (-not $SkipInstall) {
    npm ci
    if ($LASTEXITCODE -ne 0) { throw "npm ci failed with exit code $LASTEXITCODE" }
  }

  if (-not $SkipTests) {
    npm run test:unit
    if ($LASTEXITCODE -ne 0) { throw "frontend unit tests failed with exit code $LASTEXITCODE" }
    python scripts/check-design.py index.html src/index.css
    if ($LASTEXITCODE -ne 0) { throw "design guard check failed with exit code $LASTEXITCODE" }
  }

  npm run build
  if ($LASTEXITCODE -ne 0) { throw "frontend build failed with exit code $LASTEXITCODE" }

  Push-Location -LiteralPath "src-tauri"
  try {
    if (-not $SkipTests) {
      cargo test --release --features tauri/custom-protocol --locked -- --test-threads=1
      if ($LASTEXITCODE -ne 0) { throw "cargo test failed with exit code $LASTEXITCODE" }
    }
    cargo build --release --features tauri/custom-protocol --locked
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }
  } finally {
    Pop-Location
  }

  npx tauri build --bundles nsis --features tauri/custom-protocol -- --locked
  if ($LASTEXITCODE -ne 0) { throw "tauri nsis bundle failed with exit code $LASTEXITCODE" }

  $targetDir = if (-not [string]::IsNullOrWhiteSpace($env:CARGO_TARGET_DIR)) {
    $env:CARGO_TARGET_DIR
  } else {
    Join-Path $root "src-tauri\target"
  }
  $exe = Join-Path $targetDir "release\gatedock.exe"
  if (-not (Test-Path -LiteralPath $exe)) { throw "Missing release binary: $exe" }
  $outPath = if ([IO.Path]::IsPathRooted($OutDir)) { $OutDir } else { Join-Path $root $OutDir }
  if (-not (Test-Path -LiteralPath $outPath)) { New-Item -ItemType Directory -Path $outPath -Force | Out-Null }
  $artifact = Join-Path $outPath "GateDock-v$version-windows-x64.exe"
  Copy-Item -LiteralPath $exe -Destination $artifact -Force
  $nsisDir = Join-Path $targetDir "release\bundle\nsis"
  $setupSource = Get-ChildItem -LiteralPath $nsisDir -Filter "*-setup.exe" -ErrorAction SilentlyContinue |
    Sort-Object LastWriteTime -Descending |
    Select-Object -First 1
  if (-not $setupSource) { throw "Missing NSIS installer under: $nsisDir" }
  $installer = Join-Path $outPath "GateDock-v$version-windows-x64-setup.exe"
  Copy-Item -LiteralPath $setupSource.FullName -Destination $installer -Force

  $signtool = $null
  $thumbprint = $env:GATEDOCK_SIGN_CERT_THUMBPRINT
  function Invoke-GateDockSign([string]$targetFile) {
    if ([string]::IsNullOrWhiteSpace($thumbprint)) {
      throw "Sign requested but GATEDOCK_SIGN_CERT_THUMBPRINT is not set"
    }
    $timestamp = if ([string]::IsNullOrWhiteSpace($env:GATEDOCK_SIGN_TIMESTAMP_URL)) {
      "http://timestamp.digicert.com"
    } else {
      $env:GATEDOCK_SIGN_TIMESTAMP_URL
    }
    & $script:signtool sign /sha1 $thumbprint /fd sha256 /tr $timestamp /td sha256 "$targetFile"
    if ($LASTEXITCODE -ne 0) { throw "signtool sign failed with exit code $LASTEXITCODE" }
    $check = Get-AuthenticodeSignature -LiteralPath $targetFile
    if ($check.Status -ne "Valid") { throw "Signature validation failed: $($check.Status)" }
    Write-Output "Signature status: $($check.Status) ($(Split-Path -Leaf $targetFile))"
  }

  if ($Sign) {
    $signtool = $env:GATEDOCK_SIGNTOOL
    if ([string]::IsNullOrWhiteSpace($signtool)) {
      $cmd = Get-Command signtool.exe -ErrorAction SilentlyContinue
      if ($cmd) { $signtool = $cmd.Source }
    }
    if ([string]::IsNullOrWhiteSpace($signtool)) {
      $kits = Join-Path ${env:ProgramFiles(x86)} "Windows Kits\10\bin"
      if (Test-Path -LiteralPath $kits) {
        $candidate = Get-ChildItem -LiteralPath $kits -Recurse -Filter signtool.exe -ErrorAction SilentlyContinue |
          Where-Object { $_.FullName -match "x64" } |
          Sort-Object FullName -Descending |
          Select-Object -First 1
        if ($candidate) { $signtool = $candidate.FullName }
      }
    }
    if ([string]::IsNullOrWhiteSpace($signtool)) { throw "signtool.exe not found; install Windows SDK or set GATEDOCK_SIGNTOOL" }
    Invoke-GateDockSign $artifact
    Invoke-GateDockSign $installer
  } else {
    Write-Output "Signing skipped; artifacts are unsigned."
  }

  $sbom = Join-Path $outPath "sbom.cdx.json"
  python scripts/generate-sbom.py --output $sbom
  if ($LASTEXITCODE -ne 0) { throw "SBOM generation failed with exit code $LASTEXITCODE" }

  $fullScript = Join-Path $PSScriptRoot "build-full-package.ps1"
  & $fullScript -ExePath $artifact -Version $version -OutDir $outPath -SbomPath $sbom -CacheDir (Join-Path $outPath ".cache")
  if ($LASTEXITCODE -ne 0) { throw "full package build failed with exit code $LASTEXITCODE" }
  $fullZip = Join-Path $outPath "GateDock-v$version-windows-x64-full.zip"
  if (-not (Test-Path -LiteralPath $fullZip -PathType Leaf)) { throw "Missing full package: $fullZip" }

  $hash = (Get-FileHash -LiteralPath $artifact -Algorithm SHA256).Hash.ToLowerInvariant()
  $installerHash = (Get-FileHash -LiteralPath $installer -Algorithm SHA256).Hash.ToLowerInvariant()
  $fullHash = (Get-FileHash -LiteralPath $fullZip -Algorithm SHA256).Hash.ToLowerInvariant()
  $sums = Join-Path $outPath "SHA256SUMS.txt"
  $sumsText = "$hash  $(Split-Path -Leaf $artifact)`n$installerHash  $(Split-Path -Leaf $installer)`n$fullHash  $(Split-Path -Leaf $fullZip)`n"
  [IO.File]::WriteAllText($sums, $sumsText, (New-Object Text.UTF8Encoding($false)))

  $result = [ordered]@{
    version = $version
    artifact = $artifact
    bytes = (Get-Item -LiteralPath $artifact).Length
    sha256 = $hash
    installer = $installer
    installerBytes = (Get-Item -LiteralPath $installer).Length
    installerSha256 = $installerHash
    fullPackage = $fullZip
    fullPackageBytes = (Get-Item -LiteralPath $fullZip).Length
    fullPackageSha256 = $fullHash
    signed = [bool]$Sign
    checksums = $sums
    sbom = $sbom
  }
  if ($env:BG_SPOOL -and $env:BG_TASK_ID) {
    $verdict = [ordered]@{
      stage = if ($env:BG_STAGE) { $env:BG_STAGE } else { "release" }
      verdict = "pass"
      reason = "release artifact built"
      metrics = $result
    }
    $json = $verdict | ConvertTo-Json -Depth 5
    [IO.File]::WriteAllText((Join-Path $env:BG_SPOOL "$($env:BG_TASK_ID).verdict.json"), $json, (New-Object Text.UTF8Encoding($false)))
  }
  Write-Output ($result | ConvertTo-Json -Depth 4)
} catch {
  Write-Error $_
  exit 1
} finally {
  Pop-Location
}