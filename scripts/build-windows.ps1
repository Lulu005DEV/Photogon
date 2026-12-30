# Builds Photogon and its installer on Windows.
# Needs Rust (https://rustup.rs) with the MSVC build tools it asks for.
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

function Invoke-Step([string[]]$Command) {
    & $Command[0] $Command[1..($Command.Length - 1)]
    if ($LASTEXITCODE -ne 0) { throw "failed: $($Command -join ' ')" }
}

if (-not (Get-Command cargo-packager -ErrorAction SilentlyContinue)) {
    Invoke-Step @("cargo", "install", "cargo-packager", "--version", "0.11.8", "--locked")
}
Invoke-Step @("cargo", "test", "--workspace")
Invoke-Step @("cargo", "build", "--release", "-p", "photogon")
Invoke-Step @("cargo", "packager", "--release", "-p", "photogon")
Get-ChildItem dist -Filter *-setup.exe | ForEach-Object { "installer: $($_.FullName)" }
