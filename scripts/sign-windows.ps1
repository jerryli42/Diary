param(
  [Parameter(Mandatory = $true, Position = 0)][string]$File
)

# Authenticode signing for Windows executables.
#
# Certificate source (first one that is set wins):
#   DIARY_SIGN_PFX            path to a .pfx file
#   DIARY_SIGN_PFX_PASSWORD   password for that .pfx
#   DIARY_SIGN_THUMBPRINT     thumbprint of a certificate already in the store
#
# Optional:
#   DIARY_SIGN_TIMESTAMP      RFC3161 timestamp server
#                             (default http://timestamp.digicert.com, set to "" to skip)
#
# With nothing configured this exits 0 and leaves the file unsigned, so normal
# unsigned builds keep working.
#
# NOTE: keep this file ASCII-only. Windows PowerShell 5.1 reads .ps1 files
# without a BOM as ANSI, so non-ASCII text here can break parsing.

$ErrorActionPreference = 'Stop'

if (-not (Test-Path -LiteralPath $File)) {
  throw "[sign] file not found: $File"
}

$pfx     = $env:DIARY_SIGN_PFX
$pfxPass = $env:DIARY_SIGN_PFX_PASSWORD
$thumb   = $env:DIARY_SIGN_THUMBPRINT
$ts      = $env:DIARY_SIGN_TIMESTAMP

# "not set at all" vs "explicitly empty" matters: empty disables timestamping.
if (-not (Test-Path Env:\DIARY_SIGN_TIMESTAMP)) {
  $ts = 'http://timestamp.digicert.com'
}

if ([string]::IsNullOrWhiteSpace($pfx) -and [string]::IsNullOrWhiteSpace($thumb)) {
  Write-Host "[sign] no certificate configured; leaving unsigned: $File"
  exit 0
}

$cert = $null
if (-not [string]::IsNullOrWhiteSpace($pfx)) {
  if (-not (Test-Path -LiteralPath $pfx)) { throw "[sign] pfx not found: $pfx" }
  if ([string]::IsNullOrEmpty($pfxPass)) {
    $cert = New-Object System.Security.Cryptography.X509Certificates.X509Certificate2(
      (Resolve-Path -LiteralPath $pfx).Path)
  } else {
    # Get-PfxCertificate -Password only exists in PowerShell 7; this works on 5.1 too.
    $cert = New-Object System.Security.Cryptography.X509Certificates.X509Certificate2(
      (Resolve-Path -LiteralPath $pfx).Path,
      $pfxPass,
      [System.Security.Cryptography.X509Certificates.X509KeyStorageFlags]::Exportable)
  }
} else {
  $clean = $thumb -replace '\s', ''
  $cert = Get-ChildItem Cert:\CurrentUser\My, Cert:\LocalMachine\My -ErrorAction SilentlyContinue |
          Where-Object { $_.Thumbprint -eq $clean } |
          Select-Object -First 1
  if (-not $cert) { throw "[sign] no certificate with thumbprint $thumb" }
}

$target = (Resolve-Path -LiteralPath $File).Path
Write-Host "[sign] file: $target"
Write-Host "[sign] cert: $($cert.Subject)"

$base = @{
  FilePath      = $target
  Certificate   = $cert
  HashAlgorithm = 'SHA256'
}

$sig = $null
if (-not [string]::IsNullOrWhiteSpace($ts)) {
  try {
    $withTs = $base.Clone()
    $withTs['TimestampServer'] = $ts
    $sig = Set-AuthenticodeSignature @withTs
  } catch {
    Write-Warning "[sign] timestamp failed ($($_.Exception.Message)); retrying without it"
    $sig = $null
  }
}
if ($null -eq $sig -or $sig.Status -eq 'UnknownError') {
  $sig = Set-AuthenticodeSignature @base
}

$check = Get-AuthenticodeSignature -FilePath $target
Write-Host "[sign] status=$($check.Status)"
if ($check.SignerCertificate) {
  Write-Host "[sign] signer=$($check.SignerCertificate.Subject)"
  Write-Host "[sign] thumbprint=$($check.SignerCertificate.Thumbprint)"
}
if ($check.TimeStamperCertificate) {
  Write-Host "[sign] timestamp=$($check.TimeStamperCertificate.Subject)"
}

if (-not $check.SignerCertificate) {
  throw "[sign] signature missing after signing: $File"
}

# A self-signed certificate yields UnknownError/UntrustedRoot because its root is
# not in the trusted store. That is not a signing failure: the signature bytes are
# there, only the public trust chain is missing.
if ($check.Status -ne 'Valid') {
  Write-Warning ("[sign] signature present but not publicly trusted ($($check.Status)). " +
                 "Install the certificate into Trusted Root for local validity, or use a " +
                 "publicly trusted certificate. See the developer notes (local only).")
}
exit 0
