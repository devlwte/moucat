# Prueba y compila Moucat y crea su instalador en target\instalador.
# Requiere NSIS 3: https://nsis.sourceforge.io. Si no está en el PATH, indica dónde con -Nsis.
param([string]$Nsis = 'makensis')
$ErrorActionPreference = 'Stop'
$raiz = Split-Path $PSScriptRoot
Push-Location $raiz
$antes = $env:RUSTFLAGS
try {
    # sin estas sustituciones el ejecutable llevaría las rutas del equipo
    $env:RUSTFLAGS = "-C target-feature=+crt-static --remap-path-prefix=$env:USERPROFILE\.cargo=cargo --remap-path-prefix=$raiz=moucat"
    cargo test --release
    if ($LASTEXITCODE) { throw 'Fallaron las pruebas.' }
    cargo build --release
    if ($LASTEXITCODE) { throw 'No compila.' }
    $version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "(.+?)"').Groups[1].Value
    $salida = "$raiz\target\instalador"
    New-Item -ItemType Directory -Force $salida | Out-Null
    $setup = "$salida\Moucat-Setup-$version.exe"
    & $Nsis /V2 /WX /INPUTCHARSET UTF8 "/DVERSION=$version" "/DPROGRAMA=$raiz\target\release\moucat.exe" "/DSALIDA=$setup" "$PSScriptRoot\moucat.nsi"
    if ($LASTEXITCODE) { throw 'No se pudo crear el instalador.' }
    $huella = (Get-FileHash $setup).Hash.ToLower()
    [IO.File]::WriteAllText("$salida\SHA256.txt", "$huella  $(Split-Path $setup -Leaf)`n")
    "$setup`n$huella"
} finally {
    $env:RUSTFLAGS = $antes
    Pop-Location
}
