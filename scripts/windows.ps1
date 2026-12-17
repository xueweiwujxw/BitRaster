param([string]$Target, [string]$Arch, [switch]$VerifyOnly, [string]$SigningThumbprint)
$ErrorActionPreference = 'Stop'
$version = (Select-String -Path Cargo.toml -Pattern '^version = "([0-9.]+)"').Matches[0].Groups[1].Value
function Invoke-Installer([string]$File, [string]$Parameters) {
    $proc = Start-Process -FilePath $File -ArgumentList $Parameters -PassThru
    if (!$proc.WaitForExit(120000)) { $proc.Kill(); throw "Timeout running $File" }
    if ($proc.ExitCode -ne 0) { throw "$File failed with status $($proc.ExitCode)" }
}
function Set-BitRasterSignature([string]$File) {
    if (!$SigningThumbprint) { return }
    if ($SigningThumbprint -notmatch '^[A-Fa-f0-9]{40}$') { throw 'Expected a certificate thumbprint' }
    & signtool.exe sign /sha1 $SigningThumbprint /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 $File
    if ($LASTEXITCODE) { throw "Signing failed: $File" }
    & signtool.exe verify /pa /v $File
    if ($LASTEXITCODE) { throw "Signature check failed: $File" }
}
$flags = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP-'
if (!$VerifyOnly) {
    $tool = Join-Path $env:RUNNER_TEMP 'inno-setup.exe'
    $dir = Join-Path $env:RUNNER_TEMP 'inno'
    Invoke-WebRequest 'https://github.com/jrsoftware/issrc/releases/download/is-6_7_4/innosetup-6.7.4.exe' -OutFile $tool
    if ((Get-FileHash $tool -Algorithm SHA256).Hash -ne 'a549929319f9120716677c685535ca4671e4b937b5fdc87e2585f32d8eb30e8c') { throw 'Inno Setup checksum mismatch' }
    Invoke-Installer $tool "$flags /CURRENTUSER /DIR=`"$dir`""
    Set-BitRasterSignature "target\$Target\release\bitraster.exe"
    & "$dir\ISCC.exe" "/DVersion=$version" "/DArch=$Arch" "/DTarget=$Target" packaging\windows.iss
    if ($LASTEXITCODE) { throw "ISCC failed" }
}
$exe = "$env:LOCALAPPDATA\Programs\BitRaster\bitraster.exe"
$setup = (Resolve-Path "dist\BitRaster-$version-windows-$Arch-setup.exe").Path
if (!$VerifyOnly) { Set-BitRasterSignature $setup }
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'BitRaster.lnk'
$settings = "$env:LOCALAPPDATA\BitRaster"
New-Item -ItemType Directory -Path $settings -Force | Out-Null
$marker = Join-Path $settings "install-test-$([guid]::NewGuid())"
Set-Content -Path $marker -Value 'preserve'
Invoke-Installer $setup "$flags /LOG=`"$env:RUNNER_TEMP\install.log`""
if (!(Test-Path $shortcut) -or !(Test-Path $exe)) { throw 'Missing shortcut or application' }
Invoke-Installer $exe '--smoke-test'
Write-Host "Installed GUI passed: $Arch"
$uninstall = Join-Path (Split-Path $exe) 'unins000.exe'
Invoke-Installer $uninstall $flags
if ((Test-Path $exe) -or (Test-Path $shortcut) -or !(Test-Path $marker)) { throw 'Uninstall or preferences check failed' }
Remove-Item $marker
Write-Host 'Uninstalled successfully, retained preferences'
