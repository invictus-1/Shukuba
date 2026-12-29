# Builds dist\Noren-Setup-<version>.exe, the program that is its own setup.
#   pwsh -NoProfile -File build.ps1 [-Out <file>] [-Release]        -Out: write it there instead. -Release: for other people, without the word "trial".
param([string]$Out, [switch]$Release)
$ErrorActionPreference = 'Stop'; $root = $PSScriptRoot; $suite = Split-Path (Split-Path $root); Push-Location $root
try {
    # The variable takes the place of the flags in .cargo\config.toml, so those are read from there. The name of whoever built it stays out of the program.
    $config = Get-Content -Raw .cargo\config.toml; $flags = [regex]::Matches($config.Substring($config.IndexOf('rustflags')), '"([^"]+)"') | ForEach-Object { $_.Groups[1].Value }
    $env:CARGO_ENCODED_RUSTFLAGS = @($flags) + "--remap-path-prefix=$env:USERPROFILE=~", "--remap-path-prefix=$suite=." -join [char]0x1f; $env:NOREN_RELEASE = if ($Release) { '1' } else { $null }
    (Get-Process -Id $PID).PriorityClass = 'Idle'; cargo build --release --locked --offline --target-dir target\release-build; if ($LASTEXITCODE) { throw 'Noren did not build.' }
    $exe = "$root\target\release-build\release\noren.exe"; $bytes = [IO.File]::ReadAllBytes($exe)
    foreach ($text in [Text.Encoding]::Latin1.GetString($bytes), [Text.Encoding]::UTF8.GetString($bytes), [Text.Encoding]::Unicode.GetString($bytes), [Text.Encoding]::Unicode.GetString($bytes, 1, $bytes.Length - 1)) {
        if ($text -match '(?i)vcruntime140|api-ms-win-crt') { throw 'Noren needs the Visual C++ runtime.' }
        if ($text -match '(?i)users[\\/]+' + [regex]::Escape($env:USERNAME) -or $text -match '(?i)' + [regex]::Escape($suite) + '[\\/]') { throw 'Noren contains a path or the name of whoever built it.' }
    }
    $version = (Select-String Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value; if (!$Out) { New-Item -ItemType Directory -Force dist | Out-Null; $Out = "dist\Noren-Setup-$version.exe" }
    $name = (Get-Item $exe).VersionInfo.ProductName; if ($name -ne ($Release ? 'Noren' : 'Noren (trial)')) { throw "Noren calls itself '$name'." }
    Copy-Item $exe $Out; "$Out $((Get-FileHash $Out).Hash)"
} finally { $env:CARGO_ENCODED_RUSTFLAGS = $null; $env:NOREN_RELEASE = $null; Pop-Location }
