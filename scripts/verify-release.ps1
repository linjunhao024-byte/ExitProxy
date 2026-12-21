param(
  [Parameter(Mandatory = $true)]
  [string]$AssetPath,
  [string]$ChecksumPath = "",
  [switch]$RequireSignature,
  [switch]$SkipAttestation
)

$ErrorActionPreference = "Stop"

function Get-NormalizedSha256 {
  param([string]$Path)
  return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Get-ExpectedSha256 {
  param([string]$Path, [string]$FileName)
  $lines = Get-Content -LiteralPath $Path -ErrorAction Stop
  foreach ($line in $lines) {
    if ($line -match '^\s*([0-9a-fA-F]{64})\s+\*?(.+?)\s*$') {
      if ([IO.Path]::GetFileName($Matches[2]) -ieq $FileName) {
        return $Matches[1].ToLowerInvariant()
      }
    }
  }
  throw "No SHA-256 entry for '$FileName' found in $Path"
}

if (-not (Test-Path -LiteralPath $AssetPath -PathType Leaf)) {
  throw "Release asset not found: $AssetPath"
}
if ([string]::IsNullOrWhiteSpace($ChecksumPath)) {
  $ChecksumPath = Join-Path (Split-Path -Parent $AssetPath) "SHA256SUMS.txt"
}

Write-Output "Asset:    $AssetPath"
$actual = Get-NormalizedSha256 -Path $AssetPath
if (Test-Path -LiteralPath $ChecksumPath -PathType Leaf) {
  $expected = Get-ExpectedSha256 -Path $ChecksumPath -FileName ([IO.Path]::GetFileName($AssetPath))
  Write-Output "SHA-256:  $actual"
  if ($actual -ne $expected) {
    Write-Error "SHA-256 mismatch: expected $expected, got $actual"
    exit 2
  }
  Write-Output "Checksum: OK"
} else {
  throw "Checksum file not found: $ChecksumPath"
}

$isZip = [IO.Path]::GetExtension($AssetPath) -ieq ".zip"
if ($isZip) {
  if ($RequireSignature) {
    throw "Authenticode signature checks only apply to PE executables; verify the full-package ZIP with checksum and provenance attestation instead."
  }
  Write-Output "Signature status: Not applicable (ZIP archive; rely on SHA-256 and provenance attestation)."
  Write-Output "Notice: verify the bundled GateDock.exe signature after extracting the package."
} else {
  $signature = Get-AuthenticodeSignature -LiteralPath $AssetPath
  Write-Output "Signature status: $($signature.Status)"
  if ($signature.SignerCertificate) {
    Write-Output "Signer:   $($signature.SignerCertificate.Subject)"
    Write-Output "Thumbprint: $($signature.SignerCertificate.Thumbprint)"
  }
  if ($RequireSignature -and $signature.Status -ne 'Valid') {
    Write-Error "Authenticode signature is not valid (status: $($signature.Status)); this release is not signed or the certificate is not trusted."
    exit 3
  }
  if ($signature.Status -ne 'Valid') {
    Write-Output "Notice: this build is unsigned or untrusted; rely on the checksum and provenance attestation."
  }
}

if (-not $SkipAttestation) {
  $gh = Get-Command gh -ErrorAction SilentlyContinue
  if (-not $gh) {
    Write-Output "Notice: GitHub CLI (gh) not found; skipping provenance attestation verification."
    exit 0
  }
  Write-Output "Verifying build provenance attestation via GitHub CLI..."
  & $gh.Source attestation verify $AssetPath --repo linjunhao024-byte/GateDock
  if ($LASTEXITCODE -ne 0) {
    Write-Error "Provenance attestation verification failed (exit $LASTEXITCODE)."
    exit 4
  }
  Write-Output "Provenance: OK"
}