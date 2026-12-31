# Runs install.ps1 against a made-up release: functions of our own take the
# place of the commands that download. They see the installer's variables, so
# none here may have the name of one there.
$ErrorActionPreference = 'Stop'

$work = Join-Path ([IO.Path]::GetTempPath()) ([IO.Path]::GetRandomFileName())
New-Item -ItemType Directory $work | Out-Null

function Invoke-RestMethod { @{ tag_name = 'v1.2.3' } }
function Invoke-WebRequest([switch]$UseBasicParsing, $Uri, $OutFile) {
    if ($Uri -like '*/v1.2.3/tinyasr-mic_Windows_x86_64.zip') { Copy-Item "$work\release.zip" $OutFile }
    elseif ($Uri -like '*/v1.2.3/tinyasr-mic_1.2.3_checksums.txt') { Copy-Item "$work\sums.txt" $OutFile }
    else { throw "404: $Uri" }
}

# A release whose command is a file with $text, and a sum that may be wrong.
function Publish-Release($text, $hash) {
    Set-Content "$work\tinyasr-mic.exe" $text
    Compress-Archive -Force "$work\tinyasr-mic.exe" "$work\release.zip"
    if (-not $hash) { $hash = (Get-FileHash "$work\release.zip").Hash.ToLower() }
    Set-Content "$work\sums.txt" "$hash  tinyasr-mic_Windows_x86_64.zip"
}

function Assert-Installed($text) {
    $files = @(Get-ChildItem "$work\dir")
    if ($files.Count -ne 1 -or (Get-Content $files[0].FullName) -ne $text) { throw "not $text in $files" }
}

$installer = Get-Content -Raw "$PSScriptRoot\..\install.ps1"
$env:TINYASR_MIC_INSTALL_DIR = "$work\dir"
try {
    Publish-Release 'old'
    Invoke-Expression $installer
    Assert-Installed 'old'

    Publish-Release 'new' ('0' * 64)
    $failure = ''
    try { Invoke-Expression $installer } catch { $failure = "$_" }
    if ($failure -notlike '*checksum*is wrong*') { throw "a wrong checksum gave: $failure" }
    Assert-Installed 'old'

    Publish-Release 'new'
    Invoke-Expression $installer
    Assert-Installed 'new'
    Write-Host 'install.ps1: ok'
} finally {
    Remove-Item Env:TINYASR_MIC_INSTALL_DIR
    Remove-Item -Recurse -Force $work
}
