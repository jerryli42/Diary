param(
  [string]$OutDir   = '.',
  [string]$Password = 'diary-dev',
  [string]$Subject  = 'CN=Diary (self-signed dev), O=Diary Dev, C=CN',
  [switch]$Install
)

# Creates a self-signed code-signing certificate for LOCAL testing.
#
# This does NOT make the app trusted for other people: Windows SmartScreen still
# reports an unknown publisher, and security software may still block it.
# For a publicly trusted signature you need a certificate from a CA
# (for open source: SignPath Foundation). See the developer notes.
#
# Usage:
#   powershell -ExecutionPolicy Bypass -File scripts/make-dev-cert.ps1
#   powershell -ExecutionPolicy Bypass -File scripts/make-dev-cert.ps1 -Install
#
# Outputs <OutDir>/diary-dev.pfx and <OutDir>/diary-dev.cer.
#
# Keep this file ASCII-only (Windows PowerShell 5.1 reads BOM-less .ps1 as ANSI).

$ErrorActionPreference = 'Stop'

if (-not (Test-Path -LiteralPath $OutDir)) {
  New-Item -ItemType Directory -Force $OutDir | Out-Null
}
$pfxPath = Join-Path $OutDir 'diary-dev.pfx'
$cerPath = Join-Path $OutDir 'diary-dev.cer'

$rsa = [System.Security.Cryptography.RSA]::Create(3072)
$req = New-Object System.Security.Cryptography.X509Certificates.CertificateRequest(
  $Subject,
  $rsa,
  [System.Security.Cryptography.HashAlgorithmName]::SHA256,
  [System.Security.Cryptography.RSASignaturePadding]::Pkcs1)

$eku = New-Object System.Security.Cryptography.OidCollection
$eku.Add((New-Object System.Security.Cryptography.Oid('1.3.6.1.5.5.7.3.3'))) | Out-Null   # Code Signing
$req.CertificateExtensions.Add(
  (New-Object System.Security.Cryptography.X509Certificates.X509EnhancedKeyUsageExtension($eku, $false)))
$req.CertificateExtensions.Add(
  (New-Object System.Security.Cryptography.X509Certificates.X509KeyUsageExtension(
    [System.Security.Cryptography.X509Certificates.X509KeyUsageFlags]::DigitalSignature, $true)))
$req.CertificateExtensions.Add(
  (New-Object System.Security.Cryptography.X509Certificates.X509BasicConstraintsExtension($true, $false, 0, $true)))

$cert = $req.CreateSelfSigned([DateTimeOffset]::Now.AddDays(-1), [DateTimeOffset]::Now.AddYears(3))

[IO.File]::WriteAllBytes($pfxPath, $cert.Export(
  [System.Security.Cryptography.X509Certificates.X509ContentType]::Pfx, $Password))
[IO.File]::WriteAllBytes($cerPath, $cert.Export(
  [System.Security.Cryptography.X509Certificates.X509ContentType]::Cert))

Write-Host "certificate : $($cert.Subject)"
Write-Host "thumbprint  : $($cert.Thumbprint)"
Write-Host "pfx         : $pfxPath"
Write-Host "cer         : $cerPath"

if ($Install) {
  $leaf = New-Object System.Security.Cryptography.X509Certificates.X509Certificate2($cerPath)
  foreach ($storeName in @('Root', 'TrustedPublisher')) {
    $store = New-Object System.Security.Cryptography.X509Certificates.X509Store($storeName, 'CurrentUser')
    $store.Open('ReadWrite')
    $store.Add($leaf)
    $store.Close()
    Write-Host "installed into CurrentUser\\$storeName"
  }
  Write-Host 'Windows may have shown a security warning dialog; that is expected.'
} else {
  Write-Host ''
  Write-Host 'To make the signature Valid on this machine, run again with -Install'
  Write-Host '(adds the certificate to CurrentUser Root and TrustedPublisher).'
}

Write-Host ''
Write-Host 'Sign a build with:'
Write-Host "  `$env:DIARY_SIGN_PFX = '$pfxPath'"
Write-Host "  `$env:DIARY_SIGN_PFX_PASSWORD = '$Password'"
Write-Host '  ./scripts/sign-windows.ps1 <path-to-exe>'
