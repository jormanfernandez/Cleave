# Only the double-click build uses this disposable workspace.
function New-CleaveWorkspace {
    if (![Environment]::Is64BitOperatingSystem -or $env:PROCESSOR_ARCHITECTURE -ne 'AMD64') {
        throw 'Cleave necesita Windows x64.'
    }
    if (Get-Process -Name Cleave -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq "$root\Cleave.exe" }) {
        throw 'Cerrá Cleave antes de volver a compilarlo.'
    }
    $base = Get-Item -LiteralPath "$root\.local" -Force
    if ($base.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'La carpeta .local debe ser local al proyecto.' }
    # Leave room for long Cargo registry paths in Windows PowerShell.
    $name = 'build-' + [Guid]::NewGuid().ToString('N').Substring(0, 12)
    return (New-Item -ItemType Directory -Path $base.FullName -Name $name).FullName
}

function Initialize-CleaveWorkspace([string]$Directory) {
    # Keep generated modules, Cargo output and compilers separate from developer files.
    Copy-Item -LiteralPath 'assets','src','vendor','web','Cargo.toml','Cargo.lock','build.rs','package.json','pnpm-lock.yaml','tsconfig.json' -Destination $Directory -Recurse
    New-Item -ItemType Directory -Path "$Directory\docs" -Force | Out-Null
    Copy-Item -LiteralPath 'docs/MODO_AGENTE.md' -Destination "$Directory\docs"
    Set-Location -LiteralPath $Directory
    New-Item -ItemType Directory -Path '.local\pnpm' -Force | Out-Null
    $env:CARGO_TARGET_DIR = "$Directory\target"
    $env:PNPM_HOME = "$Directory\.local\pnpm-home"
    $env:Path = "$Directory\.local;$env:Path"
    Get-CleaveTool 'https://nodejs.org/dist/v24.24.0/win-x64/node.exe' '.local/node.exe' '48d1892809ac34d21aed7b21b3fbf6d6a4273b34a6637215e02f2d8fcefcb38e'
    Get-CleaveTool 'https://registry.npmjs.org/pnpm/-/pnpm-11.25.0.tgz' '.local/pnpm.tgz' '33dd0748f27e7916c4f1c8b6943461983e3453b06bbda6312a6280130b4881e5'
    tar.exe -xf .local/pnpm.tgz -C .local/pnpm --strip-components=1
    Assert-CleaveCommand 'pnpm'
}

function Remove-CleaveWorkspace([string]$Directory) {
    $work = Get-Item -LiteralPath $Directory -Force
    if ($work.Parent.FullName -ne "$root\.local" -or $work.Name -notmatch '^build-[0-9a-f]{12}$' -or
        ($work.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'Ruta temporal inesperada.'
    }
    Write-Host 'Limpiando temporales de compilación...'
    try {
        Remove-Item -LiteralPath $work.FullName -Recurse -Force -ErrorAction Stop
    } catch {
        Write-Warning "No se pudo limpiar la carpeta temporal. Podés borrarla después en $Directory"
    }
}
