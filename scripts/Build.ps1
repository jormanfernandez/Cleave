[CmdletBinding()]
param(
    [switch]$Test, [switch]$Shortcut, [switch]$LocalRust, [switch]$PrepareOnly, [switch]$NoInstall, [switch]$Portable,
    [ValidateSet('es', 'en')][Alias('Lang')][string]$Language = 'es',
    [switch]$ChooseLanguage
)

$ErrorActionPreference = 'Stop'
Import-Module Microsoft.PowerShell.Utility -Scope Local
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
if ($ChooseLanguage) {
    Write-Host 'Idioma inicial / Default language'
    Write-Host '  1. Español (Latinoamérica)  [predeterminado / default]'
    Write-Host '  2. English'
    & "$env:SystemRoot\System32\choice.exe" /C 12 /N /T 15 /D 1 /M 'Elige / Choose [1, 2]'
    if ($LASTEXITCODE -eq 2) { $Language = 'en' }
    elseif ($LASTEXITCODE -ne 1) { throw 'No se pudo seleccionar el idioma.' }
}
function Assert-CleaveCommand([string]$Name) {
    if ($LASTEXITCODE -ne 0) { throw "Falló $Name ($LASTEXITCODE)" }
}
function Get-CleaveTool([string]$Url, [string]$File, [string]$Sha256) {
    if (!(Test-Path -LiteralPath $File)) {
        Write-Host "Descargando $(Split-Path -Leaf $File)..."
        curl.exe -fsSL --retry 2 -o $File $Url
        Assert-CleaveCommand 'curl'
    }
    if ((Get-FileHash -LiteralPath $File -Algorithm SHA256).Hash -ne $Sha256) {
        throw "El SHA-256 no coincide para $File"
    }
}
function Install-CleaveMedia([string]$Downloads = '.local') {
    $loader = 'bin/WebView2Loader.dll'
    if (!(Test-Path -LiteralPath $loader)) {
        $package = Join-Path $Downloads 'webview2.crate'
        Get-CleaveTool 'https://static.crates.io/crates/webview2-com-sys/webview2-com-sys-0.34.0.crate' $package '7a82bce72db6e5ee83c68b5de1e2cd6ea195b9fbff91cb37df5884cbe3222df4'
        tar.exe -xf $package -C bin --strip-components=2 'webview2-com-sys-0.34.0/x64/WebView2Loader.dll'
        Assert-CleaveCommand 'WebView2'
    }
    if ((Get-FileHash -LiteralPath $loader -Algorithm SHA256).Hash -ne '462B36FD1BE6CA9F7563466A89E57C41EF4A4DEF3E0A84FA885D203AEA4A3AAF') {
        throw "No se pudo verificar $loader"
    }
    if (!(Test-Path bin/ffmpeg.exe) -and !(Test-Path bin/ffprobe.exe)) {
        $zip = Join-Path $Downloads 'ffmpeg.zip'
        Get-CleaveTool 'https://www.gyan.dev/ffmpeg/builds/packages/ffmpeg-9.1-essentials_build.zip' $zip 'b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd'
        tar.exe -xf $zip -C bin --strip-components=2 '*/bin/ffmpeg.exe' '*/bin/ffprobe.exe'
        Assert-CleaveCommand 'FFmpeg'
        tar.exe -xf $zip -C bin --strip-components=1 '*/LICENSE' '*/README.txt'
        Assert-CleaveCommand 'Documentación FFmpeg'
    }
    $hashes = @{
        'bin/ffmpeg.exe' = 'ED8F66CB877087A96F5BBB40A2944F0E764F2AD8870D5CB647360D912E62BC07'
        'bin/ffprobe.exe' = 'DF0199F606FAA88E9AD192732A7C3987ACFB647663534C297772E17730611A08'
    }
    foreach ($tool in $hashes.Keys) {
        if (!(Test-Path -LiteralPath $tool) -or (Get-FileHash -LiteralPath $tool -Algorithm SHA256).Hash -ne $hashes[$tool]) {
            throw "No se pudo verificar $tool para FFmpeg 9.1. Guardá tu copia de bin en otra carpeta y repetí la compilación."
        }
    }
}
function Enable-CleaveRust {
    $env:CARGO_HOME = "$PWD\.local\cargo"
    $env:RUSTUP_HOME = "$PWD\.local\rustup"
    $env:Path = "$env:CARGO_HOME\bin;$PWD\.local\llvm\bin;$env:Path"
    if (!(Test-Path .local/cargo/bin/cargo.exe)) {
        Get-CleaveTool 'https://static.rust-lang.org/rustup/archive/1.29.3/x86_64-pc-windows-gnu/rustup-init.exe' '.local/rustup-init.exe' 'f6289656ce42e1099f3cbc6f10ef6321dfde54773faf599dd36fd3b1f07d9103'
        & .local/rustup-init.exe -y --no-modify-path --profile minimal --default-host x86_64-pc-windows-gnu --default-toolchain 1.100.1 --component rustfmt
        Assert-CleaveCommand 'Rust'
    }
    if (!(Test-Path .local/llvm/bin/dlltool.exe) -or !(Test-Path .local/llvm/bin/llvm-rc.exe) -or !(Test-Path .local/llvm/bin/llvm-cvtres.exe)) {
        Get-CleaveTool 'https://github.com/mstorsjo/llvm-mingw/releases/download/20261202/llvm-mingw-20261202-ucrt-x86_64.zip' '.local/llvm.zip' '89853ceeae5863c9e69b13576d0da910b586aff5b250a3a4c2951cd71b497158'
        New-Item -ItemType Directory -Path .local/llvm -Force | Out-Null
        tar.exe -xf .local/llvm.zip -C .local/llvm --strip-components=1 '*/bin/dlltool.exe' '*/bin/llvm-dlltool.exe' '*/bin/llvm-rc.exe' '*/bin/llvm-cvtres.exe' '*/bin/libLLVM-23.dll' '*/bin/libc++.dll' '*/bin/libunwind.dll' '*/bin/libwinpthread-1.dll' '*/bin/libffi-8.dll'
        Assert-CleaveCommand 'LLVM MinGW'
    }
    $sysroot = rustc --print sysroot
    Assert-CleaveCommand 'rustc'
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = "$sysroot\lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained\x86_64-w64-mingw32-gcc.exe"
}
function New-CleaveShortcut {
    $desktop = [Environment]::GetFolderPath('Desktop')
    $shell = New-Object -ComObject WScript.Shell
    $link = $shell.CreateShortcut((Join-Path $desktop 'Cleave.lnk'))
    if ($link.TargetPath -and $link.TargetPath -ne "$root\Cleave.exe") {
        throw 'Ya existe un acceso directo a otra instalación de Cleave.'
    }
    $link.TargetPath = "$root\Cleave.exe"
    $link.WorkingDirectory = $root
    $link.IconLocation = "$root\Cleave.exe,0"
    $link.Description = if ($Language -eq 'en') { 'Cleave · Local video editor' } else { 'Cleave · Editor de video local' }
    $link.Save()
}

function Invoke-CleavePnpm {
    if ($Portable) { & '.local\node.exe' '.local\pnpm\bin\pnpm.mjs' @args }
    else { pnpm @args }
}

$vars = 'Path','CARGO_HOME','RUSTUP_HOME','CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER','CARGO_TARGET_DIR','PNPM_HOME','CLEAVE_DEFAULT_LANGUAGE'
$saved = @{}
foreach ($key in $vars) { $saved[$key] = [Environment]::GetEnvironmentVariable($key) }
$scratch = $null
Push-Location -LiteralPath $root
try {
    New-Item -ItemType Directory -Path '.local','bin' -Force | Out-Null
    if ($Portable) {
        if ($Test -or $PrepareOnly -or $NoInstall) { throw 'Usá -Portable solo para generar el ejecutable.' }
        . "$PSScriptRoot\Portable.ps1"
        $scratch = New-CleaveWorkspace
        Install-CleaveMedia $scratch
        Initialize-CleaveWorkspace $scratch
    } else {
        Install-CleaveMedia
    }
    if ($Portable -or $LocalRust -or !(Get-Command cargo -ErrorAction SilentlyContinue)) { Enable-CleaveRust }
    Invoke-CleavePnpm install --frozen-lockfile --ignore-scripts
    Assert-CleaveCommand 'pnpm install'
    if ($PrepareOnly) { return }
    Invoke-CleavePnpm run ui
    Assert-CleaveCommand 'TypeScript'
    if ($Test) {
        $env:CLEAVE_DEFAULT_LANGUAGE = 'es'
        node scripts/Icon.mjs --check
        Assert-CleaveCommand 'Ícono de Windows'
        Invoke-CleavePnpm test
        Assert-CleaveCommand 'Timeline tests'
        cargo test --locked -- --include-ignored
        Assert-CleaveCommand 'Cargo tests'
        rustc --test --edition 2018 vendor/tiny_http/src/util/equal_reader.rs -o .local/reader-tests.exe
        Assert-CleaveCommand 'Compilar pruebas del lector'
        & .local/reader-tests.exe
        Assert-CleaveCommand 'Pruebas del lector'
        node tests/ui-regression.mjs
        Assert-CleaveCommand 'Apertura y guardado'
        cargo build --locked
        Assert-CleaveCommand 'Cargo debug'
        node tests/agent.mjs
        Assert-CleaveCommand 'Agente local'
        node tests/agent-workflow.mjs
        Assert-CleaveCommand 'Flujo del agente local'
        node tests/editor.mjs
        Assert-CleaveCommand 'Editor'
    }
    $env:CLEAVE_DEFAULT_LANGUAGE = $Language.ToLowerInvariant()
    cargo build --release --locked
    Assert-CleaveCommand 'Cargo release'
    if ($NoInstall) { return }
    Copy-Item -LiteralPath target/release/cleave.exe -Destination "$root\Cleave.exe" -Force
    if ($Shortcut) { New-CleaveShortcut }
    Write-Output "Listo en $root\Cleave.exe"
} finally {
    Pop-Location
    foreach ($key in $vars) {
        if ($null -eq $saved[$key]) {
            [Environment]::SetEnvironmentVariable($key, [NullString]::Value, 'Process')
        } else {
            [Environment]::SetEnvironmentVariable($key, $saved[$key], 'Process')
        }
    }
    if ($scratch) { Remove-CleaveWorkspace $scratch }
}
