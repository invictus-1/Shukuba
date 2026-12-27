# Builds dist\Kaido-Setup-<version>.exe, the program that is its own setup, with the switch for Explorer's place in it.
#   pwsh -NoProfile -File build.ps1 [-Out <file>] [-Plain]        -Out: write it there instead. -Plain: without the switch.
param([string]$Out, [switch]$Plain)
$ErrorActionPreference = 'Stop'; $root = $PSScriptRoot; $suite = Split-Path (Split-Path $root); Push-Location $root
try {
    # The variable takes the place of the flags in .cargo\config.toml, so those are read from there. The name of whoever built it stays out of the program.
    $config = Get-Content -Raw .cargo\config.toml; $flags = [regex]::Matches($config.Substring($config.IndexOf('rustflags')), '"([^"]+)"') | ForEach-Object { $_.Groups[1].Value }
    $env:CARGO_ENCODED_RUSTFLAGS = @($flags) + "--remap-path-prefix=$env:USERPROFILE=~", "--remap-path-prefix=$suite=." -join [char]0x1f; $env:KAIDO_RELEASE = '1'
    $what = if ($Plain) { @() } else { '--features', 'place' }
    (Get-Process -Id $PID).PriorityClass = 'Idle'; cargo build --release --locked --offline --target-dir target\release-build @what; if ($LASTEXITCODE) { throw 'Kaido did not build.' }
    $exe = "$root\target\release-build\release\kaido.exe"; $bytes = [IO.File]::ReadAllBytes($exe)
    foreach ($text in [Text.Encoding]::Latin1.GetString($bytes), [Text.Encoding]::UTF8.GetString($bytes), [Text.Encoding]::Unicode.GetString($bytes), [Text.Encoding]::Unicode.GetString($bytes, 1, $bytes.Length - 1)) {
        if ($text -match '(?i)vcruntime140|api-ms-win-crt') { throw 'Kaido needs the Visual C++ runtime.' }
        if ($text -match '(?i)users[\\/]+' + [regex]::Escape($env:USERNAME) -or $text -match '(?i)' + [regex]::Escape($suite) + '[\\/]') { throw 'Kaido contains a path or the name of whoever built it.' }
    }
    $name = (Get-Item $exe).VersionInfo.ProductName; if ($name -ne "Kaid$([char]0x14d)") { throw "Kaido calls itself '$name' in its properties." }
    $version = (Select-String Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value; if (!$Out) { New-Item -ItemType Directory -Force dist | Out-Null; $Out = "dist\Kaido-Setup-$version.exe" }
    Copy-Item $exe $Out; "$Out $((Get-FileHash $Out).Hash)"
} finally { $env:CARGO_ENCODED_RUSTFLAGS = $null; $env:KAIDO_RELEASE = $null; Pop-Location }
