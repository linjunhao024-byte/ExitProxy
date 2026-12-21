param(
  [Parameter(Mandatory = $true)]
  [string]$ExePath,
  [Parameter(Mandatory = $true)]
  [string]$Version,
  [string]$OutDir = "release",
  [string]$SbomPath = "release/sbom.cdx.json",
  [string]$CacheDir = "release/.cache"
)

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
$root = Split-Path -Parent $PSScriptRoot

function Resolve-RepoPath {
  param([string]$PathValue)
  if ([IO.Path]::IsPathRooted($PathValue)) { return $PathValue }
  return Join-Path $root $PathValue
}

function Get-FileSha256 {
  param([string]$PathValue)
  return (Get-FileHash -LiteralPath $PathValue -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Get-VerifiedArtifact {
  param([string]$Url, [string]$ExpectedSha256)
  $leaf = [IO.Path]::GetFileName(([Uri]$Url).AbsolutePath)
  if ([string]::IsNullOrWhiteSpace($leaf)) { throw "无法从 URL 解析文件名：$Url" }
  $target = Join-Path $script:CacheRoot $leaf
  if (Test-Path -LiteralPath $target -PathType Leaf) {
    if ((Get-FileSha256 -PathValue $target) -eq $ExpectedSha256.ToLowerInvariant()) {
      return $target
    }
    Remove-Item -LiteralPath $target -Force
  }
  $temp = "$target.part-$PID"
  & curl.exe -fsSL --retry 2 --connect-timeout 20 --max-time 600 -o $temp $Url
  if ($LASTEXITCODE -ne 0) {
    if (Test-Path -LiteralPath $temp) { Remove-Item -LiteralPath $temp -Force }
    throw "下载内置组件失败（curl exit $LASTEXITCODE）：$Url"
  }
  $actual = Get-FileSha256 -PathValue $temp
  if ($actual -ne $ExpectedSha256.ToLowerInvariant()) {
    Remove-Item -LiteralPath $temp -Force
    throw "内置组件 SHA-256 校验失败：$Url 期望 $ExpectedSha256 实际 $actual"
  }
  Move-Item -LiteralPath $temp -Destination $target -Force
  return $target
}

function Expand-ZipStrict {
  param([string]$ZipPath, [string]$Destination)
  New-Item -ItemType Directory -Path $Destination -Force | Out-Null
  & tar.exe -xf $ZipPath -C $Destination
  if ($LASTEXITCODE -ne 0) { throw "解压失败（tar exit $LASTEXITCODE）：$ZipPath" }
}

function Find-SingleFile {
  param([string]$Directory, [string]$Name)
  $match = Get-ChildItem -LiteralPath $Directory -Recurse -File |
    Where-Object { $_.Name -ieq $Name } |
    Select-Object -First 1
  if (-not $match) { throw "压缩包内未找到 $Name（$Directory）" }
  return $match
}

try {
  $exe = Resolve-RepoPath $ExePath
  $outPath = Resolve-RepoPath $OutDir
  $sbom = Resolve-RepoPath $SbomPath
  $script:CacheRoot = Resolve-RepoPath $CacheDir
  if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw "缺少 GateDock.exe：$exe" }
  if (-not (Test-Path -LiteralPath $sbom -PathType Leaf)) { throw "缺少 SBOM 文件：$sbom" }
  New-Item -ItemType Directory -Path $outPath -Force | Out-Null
  New-Item -ItemType Directory -Path $script:CacheRoot -Force | Out-Null

  $manifest = Get-Content -LiteralPath (Join-Path $root "src-tauri\runtime-sources.json") -Raw | ConvertFrom-Json
  $singBox = $manifest.sources | Where-Object { $_.id -eq "sing-box" } | Select-Object -First 1
  if (-not $singBox) { throw "runtime-sources.json 中缺少 sing-box 条目" }
  $bundledMeta = Get-Content -LiteralPath (Join-Path $root "scripts\bundled-runtime.json") -Raw | ConvertFrom-Json
  $wintun = $bundledMeta.wintun
  if (-not $wintun) { throw "scripts/bundled-runtime.json 中缺少 wintun 条目" }

  $work = Join-Path $env:TEMP ("gatedock-full-" + [Guid]::NewGuid().ToString("N"))
  New-Item -ItemType Directory -Path $work -Force | Out-Null
  $stagingName = "GateDock-v$Version-windows-x64-full"
  $staging = Join-Path $outPath $stagingName
  $zipPath = Join-Path $outPath "$stagingName.zip"
  try {
    $singBoxZip = Get-VerifiedArtifact -Url $singBox.url -ExpectedSha256 $singBox.sha256
    $singBoxDir = Join-Path $work "sing-box"
    Expand-ZipStrict -ZipPath $singBoxZip -Destination $singBoxDir
    $singBoxExe = Find-SingleFile -Directory $singBoxDir -Name $singBox.exe
    $singBoxLicense = Find-SingleFile -Directory $singBoxDir -Name "LICENSE"

    $wintunZip = Get-VerifiedArtifact -Url $wintun.url -ExpectedSha256 $wintun.sha256
    $wintunDir = Join-Path $work "wintun"
    Expand-ZipStrict -ZipPath $wintunZip -Destination $wintunDir
    $wintunDllRel = ([string]$wintun.dllPath) -replace "/", "\"
    $wintunLicenseRel = ([string]$wintun.licensePath) -replace "/", "\"
    $wintunDll = Join-Path $wintunDir $wintunDllRel
    $wintunLicense = Join-Path $wintunDir $wintunLicenseRel
    if (-not (Test-Path -LiteralPath $wintunDll -PathType Leaf)) { throw "Wintun 压缩包缺少 $wintunDllRel" }
    if (-not (Test-Path -LiteralPath $wintunLicense -PathType Leaf)) { throw "Wintun 压缩包缺少 $wintunLicenseRel" }
    if ($wintun.dllSha256) {
      $actualDll = Get-FileSha256 -PathValue $wintunDll
      if ($actualDll -ne ([string]$wintun.dllSha256).ToLowerInvariant()) {
        throw "wintun.dll SHA-256 与 scripts/bundled-runtime.json 不一致"
      }
    }

    if (Test-Path -LiteralPath $staging) { Remove-Item -LiteralPath $staging -Recurse -Force }
    if (Test-Path -LiteralPath $zipPath) { Remove-Item -LiteralPath $zipPath -Force }
    New-Item -ItemType Directory -Path (Join-Path $staging "cores\sing-box") -Force | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $staging "licenses") -Force | Out-Null

    Copy-Item -LiteralPath $exe -Destination (Join-Path $staging "GateDock.exe") -Force
    Copy-Item -Path (Join-Path $singBoxExe.Directory.FullName "*") -Destination (Join-Path $staging "cores\sing-box") -Recurse -Force
    Copy-Item -LiteralPath $wintunDll -Destination (Join-Path $staging "wintun.dll") -Force

    Copy-Item -LiteralPath (Join-Path $root "LICENSE") -Destination (Join-Path $staging "licenses\GateDock-LICENSE.txt") -Force
    Copy-Item -LiteralPath (Join-Path $root "THIRD_PARTY_NOTICES.md") -Destination (Join-Path $staging "licenses\THIRD_PARTY_NOTICES.md") -Force
    Copy-Item -LiteralPath $singBoxLicense.FullName -Destination (Join-Path $staging "licenses\sing-box-LICENSE.txt") -Force
    Copy-Item -LiteralPath $wintunLicense -Destination (Join-Path $staging "licenses\wintun-LICENSE.txt") -Force
    Copy-Item -LiteralPath $sbom -Destination (Join-Path $staging "sbom.cdx.json") -Force

    $sourceNote = @"
# Bundled Third-Party Source Availability / 随包第三方组件源码说明

This full package redistributes the following unmodified third-party binaries alongside GateDock:

- **GateDock** (GPL-3.0-only): source code and release history are published at https://github.com/linjunhao024-byte/GateDock .
- **sing-box $($singBox.version)** (GPL-3.0-or-later): bundled under ``cores/sing-box/``. The exact upstream source corresponding to this binary is published by SagerNet at $($singBox.project) under tag ``$($singBox.version)`` (source archive: $($singBox.project)/archive/refs/tags/$($singBox.version).tar.gz). GateDock does not modify sing-box; its license text is in ``sing-box-LICENSE.txt``.
- **Wintun $($wintun.version)** (Wintun Prebuilt Binaries License): ``wintun.dll`` is redistributed unmodified alongside GateDock, which uses it only through the public Wintun API for TUN mode. License text is in ``wintun-LICENSE.txt``; project page: $($wintun.project).

GateDock is an independent project and is not affiliated with or endorsed by the sing-box, Wintun, WireGuard, Xray-core, Mihomo, v2rayN, or Clash projects.
"@
    [IO.File]::WriteAllText((Join-Path $staging "licenses\SOURCE_AVAILABILITY.md"), $sourceNote + "`n", (New-Object Text.UTF8Encoding($false)))

    $bundleInfo = [ordered]@{
      schemaVersion = 1
      package = "GateDock-$Version-windows-x64-full"
      gateDockVersion = $Version
      bundledCores = @(
        [ordered]@{
          id = $singBox.id
          version = $singBox.version
          sha256 = $singBox.sha256
          url = $singBox.url
          license = $singBox.license
          project = $singBox.project
        }
      )
      wintun = [ordered]@{
        version = $wintun.version
        sha256 = $wintun.sha256
        dllSha256 = $wintun.dllSha256
        url = $wintun.url
        license = $wintun.license
        project = $wintun.project
      }
    }
    [IO.File]::WriteAllText(
      (Join-Path $staging "BUNDLED_RUNTIME.json"),
      ($bundleInfo | ConvertTo-Json -Depth 6) + "`n",
      (New-Object Text.UTF8Encoding($false))
    )

    Compress-Archive -Path (Join-Path $staging "*") -DestinationPath $zipPath -CompressionLevel Optimal
    $fullHash = Get-FileSha256 -PathValue $zipPath
    $fullBytes = (Get-Item -LiteralPath $zipPath).Length
    $result = [ordered]@{
      version = $Version
      fullZip = $zipPath
      bytes = $fullBytes
      sha256 = $fullHash
      bundledSingBox = $singBox.version
      bundledWintun = $wintun.version
    }
    [IO.File]::WriteAllText(
      (Join-Path $outPath "full-package.json"),
      ($result | ConvertTo-Json -Depth 4) + "`n",
      (New-Object Text.UTF8Encoding($false))
    )
    Write-Output ($result | ConvertTo-Json -Depth 4)
  } finally {
    if (Test-Path -LiteralPath $staging) { Remove-Item -LiteralPath $staging -Recurse -Force -ErrorAction SilentlyContinue }
    if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue }
  }
} catch {
  Write-Error $_
  throw
}