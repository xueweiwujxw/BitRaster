param([string]$Target, [string]$Arch, [switch]$VerifyOnly, [string]$SigningThumbprint)
$ErrorActionPreference = 'Stop'
$version = (Select-String -Path Cargo.toml -Pattern '^version = "([0-9.]+)"').Matches[0].Groups[1].Value
$temporarySubject = 'CN=BitRaster Temporary Code Signing'
function Invoke-Installer([string]$File, [string]$Parameters) {
    $proc = Start-Process -FilePath $File -ArgumentList $Parameters -PassThru
    if (!$proc.WaitForExit(120000)) { $proc.Kill(); throw "Timeout running $File" }
    if ($proc.ExitCode -ne 0) { throw "$File failed with status $($proc.ExitCode)" }
}
function Confirm-BitRasterSignature([string]$File, [string]$Expected) {
    $signature = Get-AuthenticodeSignature -LiteralPath $File
    $cert = $signature.SignerCertificate
    if (!$cert -or $signature.SignatureType -ne 'Authenticode' -or ($Expected -and $cert.Thumbprint -ne $Expected)) {
        throw "Missing or unexpected embedded signature on $File"
    }
    if ($cert.Subject -eq $temporarySubject -and $cert.Issuer -eq $cert.Subject) {
        # WinTrust reports CERT_E_UNTRUSTEDROOT for a self-signed leaf.
        # Never install it into Root or TrustedPublisher, even on the build host.
        $untrustedRoot = [ComponentModel.Win32Exception]::new([int]0x800B0109).Message
        if ($signature.Status -notin @('NotTrusted', 'Valid') -and
            !($signature.Status -eq 'UnknownError' -and $signature.StatusMessage.Contains($untrustedRoot))) {
            throw "Invalid signature on $File ($($signature.Status)): $($signature.StatusMessage)"
        }
    } elseif ($signature.Status -ne 'Valid') {
        throw "Invalid signature on $File ($($signature.Status)): $($signature.StatusMessage)"
    }
    Write-Host "Authenticode: $File | $($cert.Thumbprint) | $($signature.Status)"
    return $cert.Thumbprint
}

$flags = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP-'
if (!$VerifyOnly) {
    $tool = Join-Path $env:RUNNER_TEMP 'inno-setup.exe'
    $dir = Join-Path $env:RUNNER_TEMP 'inno'
    Invoke-WebRequest 'https://github.com/jrsoftware/issrc/releases/download/is-6_7_4/innosetup-6.7.4.exe' -OutFile $tool
    if ((Get-FileHash $tool -Algorithm SHA256).Hash -ne 'a549929319f9120716677c685535ca4671e4b937b5fdc87e2585f32d8eb30e8c') { throw 'Inno Setup checksum mismatch' }
    Invoke-Installer $tool "$flags /CURRENTUSER /DIR=`"$dir`""
    $temporary = $null
    $signTool = (Get-Command signtool.exe -CommandType Application | Select-Object -First 1).Source
    try {
        $timestamp = @()
        if ($SigningThumbprint) {
            if ($SigningThumbprint -notmatch '^[A-Fa-f0-9]{40}$') { throw 'Invalid certificate thumbprint' }
            $timestamp = @('/tr', 'http://timestamp.digicert.com', '/td', 'SHA256')
        } else {
            $temporary = New-SelfSignedCertificate -Type CodeSigningCert -Subject $temporarySubject `
                -CertStoreLocation 'Cert:\CurrentUser\My' -HashAlgorithm SHA256 -KeyLength 3072 `
                -KeyExportPolicy NonExportable -NotAfter (Get-Date).AddYears(1)
            $SigningThumbprint = $temporary.Thumbprint
            if (!$SigningThumbprint) { throw 'Could not create a temporary certificate' }
        }
        # Sign a staging copy so the cached Cargo output never retains a previous signature.
        $stage = Join-Path $env:RUNNER_TEMP 'bitraster.exe'
        Copy-Item "target\$Target\release\bitraster.exe" $stage -Force
        & $signTool sign /sha1 $SigningThumbprint /fd SHA256 @timestamp $stage
        if ($LASTEXITCODE) { throw 'Application signing failed' }
        $null = Confirm-BitRasterSignature $stage $SigningThumbprint
        $programHash = (Get-FileHash $stage -Algorithm SHA256).Hash
        $command = '$q' + $signTool + '$q sign /sha1 ' + $SigningThumbprint + ' /fd SHA256 ' + ($timestamp -join ' ') + ' $f'
        & "$dir\ISCC.exe" "/DVersion=$version" "/DArch=$Arch" "/DAppBinary=$stage" "/Sbitraster=$command" packaging\windows.iss
        if ($LASTEXITCODE) { throw 'Installer signing or compilation failed' }
    } finally {
        if ($temporary) { Remove-Item -LiteralPath "Cert:\CurrentUser\My\$($temporary.Thumbprint)" -DeleteKey }
    }
}
$exe = "$env:LOCALAPPDATA\Programs\BitRaster\bitraster.exe"
$setup = (Resolve-Path "dist\BitRaster-$version-windows-$Arch-setup.exe").Path
$signer = Confirm-BitRasterSignature $setup $SigningThumbprint
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'BitRaster.lnk'
$settings = "$env:LOCALAPPDATA\BitRaster"
New-Item -ItemType Directory -Path $settings -Force | Out-Null
$marker = Join-Path $settings "install-test-$([guid]::NewGuid())"
Set-Content -Path $marker -Value 'preserve'
Invoke-Installer $setup "$flags /LOG=`"$env:RUNNER_TEMP\install.log`""
if (!(Test-Path $shortcut) -or !(Test-Path $exe)) { throw 'Missing shortcut or application' }
$null = Confirm-BitRasterSignature $exe $signer
if (!$VerifyOnly -and (Get-FileHash $exe -Algorithm SHA256).Hash -ne $programHash) { throw 'Installed binary changed' }
Invoke-Installer $exe '--smoke-test'
Write-Host "Installed GUI passed: $Arch"
$uninstall = Join-Path (Split-Path $exe) 'unins000.exe'
$null = Confirm-BitRasterSignature $uninstall $signer
Invoke-Installer $uninstall $flags
if ((Test-Path $exe) -or (Test-Path $shortcut) -or !(Test-Path $marker)) { throw 'Uninstall or preferences check failed' }
Remove-Item $marker
Write-Host 'Uninstalled successfully, retained preferences'
