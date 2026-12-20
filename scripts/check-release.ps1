$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Push-Location -LiteralPath $root
try {
  # Generic patterns only: never store real personal names/IDs in this public script.
  $patterns = @(
    'C:\\{1,2}Users\\{1,2}(?!Demo\b|<user>)[A-Za-z0-9._-]+',
    'D:\\{1,2}Software\\{1,2}',
    'D:\\{1,2}CODE\.config',
    '-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----'
  )
  $excludeDirs = @("node_modules", "dist", "target", "release", "test-bundle", ".git", "gen")
  $files = Get-ChildItem -LiteralPath $root -Recurse -File -Force | Where-Object {
    if ($_.FullName -eq $PSCommandPath) { return $false }
    $rel = $_.FullName.Substring($root.Length).TrimStart([char[]]@('\', '/'))
    $parts = $rel -split "[\\/]"
    -not ($parts | Where-Object { $excludeDirs -contains $_ }) -and
    $_.Extension -notin @(".png", ".ico", ".icns", ".exe", ".zip", ".db", ".lock")
  }
  $errors = @()
  foreach ($file in $files) {
    $text = Get-Content -LiteralPath $file.FullName -Raw -ErrorAction SilentlyContinue
    if ($null -eq $text) { continue }
    foreach ($pattern in $patterns) {
      if ($text -match $pattern) {
        $errors += "Personal/private marker '$pattern' found in $($file.FullName)"
        break
      }
    }
  }
  if ($errors.Count -gt 0) {
    $errors | ForEach-Object { Write-Error $_ }
    exit 1
  }
  Write-Output "release hygiene check passed ($($files.Count) files scanned)"
} finally {
  Pop-Location
}