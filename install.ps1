# Installs tinyasr-mic from its releases on GitHub:
#
#   irm https://raw.githubusercontent.com/henomis/tinyasr-mic/main/install.ps1 | iex
#
# TINYASR_MIC_VERSION picks a release, such as v0.1.0, instead of the latest.
# TINYASR_MIC_INSTALL_DIR is where the binary goes, instead of
# %LOCALAPPDATA%\Programs\tinyasr-mic.

# In a block of its own, so that nothing of it stays in the user's session.
& {
    $ErrorActionPreference = 'Stop'
    # Windows PowerShell downloads many times slower with the progress shown.
    $ProgressPreference = 'SilentlyContinue'

    $repo = 'henomis/tinyasr-mic'
    if (-not [Environment]::Is64BitOperatingSystem) {
        throw "there is no release for 32-bit Windows: build it from https://github.com/$repo"
    }

    $version = $env:TINYASR_MIC_VERSION
    if (-not $version) {
        try {
            $version = (Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest").tag_name
        } catch {
            throw "could not find the latest release: $_"
        }
    }
    if ($version -notmatch '^v[0-9]') {
        throw "'$version' is not a release: one is named like v0.1.0"
    }

    $dir = $env:TINYASR_MIC_INSTALL_DIR
    if (-not $dir) { $dir = Join-Path $env:LOCALAPPDATA 'Programs\tinyasr-mic' }
    $archive = 'tinyasr-mic_Windows_x86_64.zip'
    $url = "https://github.com/$repo/releases/download/$version"
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ([IO.Path]::GetRandomFileName())
    New-Item -ItemType Directory $tmp | Out-Null
    try {
        Write-Host "downloading tinyasr-mic $version"
        Invoke-WebRequest -UseBasicParsing "$url/$archive" -OutFile "$tmp/$archive"
        Invoke-WebRequest -UseBasicParsing "$url/tinyasr-mic_$($version.Substring(1))_checksums.txt" -OutFile "$tmp/sums.txt"

        # What was downloaded must be what was released.
        # .NET does it, and unpacks: the commands for that are scripts, which a
        # new Windows does not let run.
        $sha256 = [Security.Cryptography.SHA256]::Create()
        $hash = [BitConverter]::ToString($sha256.ComputeHash([IO.File]::ReadAllBytes("$tmp/$archive"))) -replace '-'
        if ((Get-Content "$tmp/sums.txt") -notcontains "$hash  $archive") {
            throw "the checksum of $archive is wrong: nothing was installed"
        }

        Add-Type -AssemblyName System.IO.Compression.FileSystem
        [IO.Compression.ZipFile]::ExtractToDirectory("$tmp/$archive", "$tmp/new")
        New-Item -ItemType Directory -Force $dir | Out-Null
        $dir = (Resolve-Path -LiteralPath $dir).ProviderPath
        $exe = Join-Path $dir 'tinyasr-mic.exe'
        $new = "$exe.new"
        Copy-Item "$tmp/new\tinyasr-mic.exe" $new
        try {
            # Moved into place in one step.
            if (Test-Path -LiteralPath $exe) {
                [IO.File]::Replace($new, $exe, [NullString]::Value)
            } else {
                [IO.File]::Move($new, $exe)
            }
        } catch {
            Remove-Item -LiteralPath $new
            throw "could not write ${exe}: if tinyasr-mic is running, stop it and try again. $_"
        }
    } finally {
        Remove-Item -Recurse -Force -LiteralPath $tmp
    }
    Write-Host "installed tinyasr-mic $version in $dir"

    $cmd = 'tinyasr-mic'
    if (($env:Path -split ';') -notcontains $dir) {
        $cmd = "& '$exe'"
        Write-Host "`n$dir is not on your PATH. To add it:"
        Write-Host "  [Environment]::SetEnvironmentVariable('Path', [Environment]::GetEnvironmentVariable('Path', 'User') + ';$dir', 'User')"
        Write-Host 'then open a new terminal.'
    }
    Write-Host "`nget the models of your languages, English here:"
    Write-Host "  $cmd setup en"
}
