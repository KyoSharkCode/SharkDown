<#
Descarga las herramientas que van con SharkDown y comprueba su huella SHA-256:
yt-dlp (motor de descargas), Deno (el motor de JavaScript que YouTube exige) y FFmpeg
(ffmpeg y ffprobe, para unir, convertir y recortar). Las deja en <Destino>\herramientas
y los textos legales de FFmpeg en <Destino>\licenses.

Uso, en Windows y desde la raíz del repositorio:
  pwsh tools\herramientas.ps1 -Destino dist\SharkDown   # lo que hace la compilación
  pwsh tools\herramientas.ps1 -Destino target\debug     # para probar con «cargo run»

Las versiones y sus huellas están fijadas aquí abajo, y cada descarga se compara además
con las sumas que publica el propio proyecto, cuando se pueden leer. Para cambiar una
versión: cámbiala, deja su huella vacía y ejecuta el script; muestra la huella nueva y
sigue con un aviso, y después hay que fijarla aquí. Cualquier diferencia es un error.
Al cambiar FFmpeg, cambiar también el código fuente que se publica con cada versión
(FFMPEG_* y X264_COMMIT en .github/workflows/build.yml) y licenses/LEEME.md.
#>
param(
    [Parameter(Mandatory = $true)] [string] $Destino
)

$ErrorActionPreference = 'Stop'
# Sin la barra de progreso, Invoke-WebRequest descarga mucho más rápido.
$ProgressPreference = 'SilentlyContinue'

$YtDlp = @{ Version = '2026.12.06'; Sha256 = 'ac8abef21e2c2a6a341cff7969b05497aad40390b22beb5ab1bd1cdcf8792df5' }
$Deno = @{ Version = '2.9.8'; Sha256 = 'cba84b26e0df5ae7f74fc66b86a95b866872a86292ebd84fa1e959927edd93bf' }
$FFmpeg = @{ Version = '9.0.2'; Sha256 = '60f467265b1e312373dbcd92200c2618a74850f98d3d078e94296bb3fa2047ba' }

$Destino = [IO.Path]::GetFullPath($Destino, (Get-Location).Path)
$Herramientas = Join-Path $Destino 'herramientas'
$Licencias = Join-Path $Destino 'licenses'
$Temporal = Join-Path ([IO.Path]::GetTempPath()) 'sharkdown-herramientas'
New-Item -ItemType Directory -Force $Herramientas, $Licencias, $Temporal | Out-Null

function Huella([string] $Archivo) {
    (Get-FileHash -Algorithm SHA256 $Archivo).Hash.ToLower()
}

# La huella que publica el proyecto: una lista de sumas («<huella>  <archivo>»), una huella
# sola, o la salida de Get-FileHash (Deno), con la ruta del archivo en la misma línea.
function Publicada([string] $Url, [string] $Nombre) {
    try {
        $texto = (Invoke-WebRequest -UseBasicParsing $Url).Content
        if ($texto -is [byte[]]) { $texto = [Text.Encoding]::UTF8.GetString($texto) }
    } catch {
        return $null
    }
    $lineas = @($texto -split "`r?`n" | ForEach-Object { $_.Trim() } | Where-Object { $_ })
    foreach ($linea in $lineas) {
        if ($linea -match '^[0-9a-fA-F]{64}$') { return $linea.ToLower() }
        $partes = $linea -split '\s+'
        $archivo = ($partes[-1].TrimStart('*') -split '[\\/]')[-1]
        if ($partes.Count -ge 2 -and $archivo -eq $Nombre) {
            $huella = $partes | Where-Object { $_ -match '^[0-9a-fA-F]{64}$' } | Select-Object -First 1
            if ($huella) { return $huella.ToLower() }
        }
    }
    # Get-FileHash en forma de lista: la huella y la ruta en líneas distintas.
    $huellas = @([regex]::Matches($texto, '\b[0-9a-fA-F]{64}\b') | ForEach-Object { $_.Value.ToLower() } | Select-Object -Unique)
    if ($huellas.Count -eq 1 -and $texto.Contains($Nombre)) { return $huellas[0] }
    return $null
}

# Descarga $Url y comprueba su huella: la fijada o, si aún no la hay, la publicada.
function Descargar([string] $Url, [string] $Nombre, [string] $Fijada, [string] $Sumas) {
    $archivo = Join-Path $Temporal $Nombre
    Write-Host "Descargando $Nombre…"
    Invoke-WebRequest -UseBasicParsing $Url -OutFile $archivo
    $huella = Huella $archivo
    if ($Fijada -and $huella -ne $Fijada) { throw "La huella de $Nombre no coincide: $huella (se esperaba $Fijada)" }
    $publicada = if ($Sumas) { Publicada $Sumas $Nombre } else { $null }
    if ($publicada -and $publicada -ne $huella) {
        throw "La huella de $Nombre no coincide con la que publica su proyecto: $huella (publicada: $publicada)"
    }
    $origen = if ($publicada) { 'coincide con la publicada' } else { 'sin huella publicada con la que compararla' }
    if ($Fijada) {
        Write-Host "Huella de $Nombre fijada ($origen)"
    } else {
        Write-Host "::warning::Huella de $Nombre sin fijar ($origen): $huella"
    }
    return $archivo
}

# yt-dlp: un solo ejecutable.
$base = "https://github.com/yt-dlp/yt-dlp/releases/download/$($YtDlp.Version)"
$archivo = Descargar "$base/yt-dlp.exe" 'yt-dlp.exe' $YtDlp.Sha256 "$base/SHA2-256SUMS"
Copy-Item $archivo (Join-Path $Herramientas 'yt-dlp.exe') -Force

# Deno: un .zip con deno.exe.
$nombre = 'deno-x86_64-pc-windows-msvc.zip'
$base = "https://github.com/denoland/deno/releases/download/v$($Deno.Version)"
$archivo = Descargar "$base/$nombre" $nombre $Deno.Sha256 "$base/$nombre.sha256sum"
$carpeta = Join-Path $Temporal 'deno'
Remove-Item -Recurse -Force $carpeta -ErrorAction SilentlyContinue
Expand-Archive $archivo $carpeta
Copy-Item (Join-Path $carpeta 'deno.exe') $Herramientas -Force

# FFmpeg: la compilación «essentials» de Gyan Doshi (ffmpeg.exe y ffprobe.exe sin DLL).
$nombre = "ffmpeg-$($FFmpeg.Version)-essentials_build.zip"
$url = "https://github.com/GyanD/codexffmpeg/releases/download/$($FFmpeg.Version)/$nombre"
$archivo = Descargar $url $nombre $FFmpeg.Sha256 "https://www.gyan.dev/ffmpeg/builds/packages/$nombre.sha256"
$carpeta = Join-Path $Temporal 'ffmpeg'
Remove-Item -Recurse -Force $carpeta -ErrorAction SilentlyContinue
Expand-Archive $archivo $carpeta
$raiz = Get-ChildItem $carpeta -Directory | Select-Object -First 1
Copy-Item (Join-Path $raiz.FullName 'bin\ffmpeg.exe'), (Join-Path $raiz.FullName 'bin\ffprobe.exe') $Herramientas -Force
Copy-Item (Join-Path $raiz.FullName 'LICENSE') (Join-Path $Licencias 'FFmpeg-LICENSE.txt') -Force
Copy-Item (Join-Path $raiz.FullName 'README.txt') (Join-Path $Licencias 'FFmpeg-README.txt') -Force

# Cada herramienta responde con la versión fijada.
$respuesta = (& (Join-Path $Herramientas 'yt-dlp.exe') --version).Trim()
if ($respuesta -ne $YtDlp.Version) { throw "yt-dlp responde «$respuesta», no $($YtDlp.Version)" }
$respuesta = (& (Join-Path $Herramientas 'deno.exe') --version | Select-Object -First 1)
if ($respuesta -notmatch [regex]::Escape($Deno.Version)) { throw "Deno responde «$respuesta»" }
foreach ($programa in 'ffmpeg.exe', 'ffprobe.exe') {
    $respuesta = (& (Join-Path $Herramientas $programa) -version | Select-Object -First 1)
    if ($respuesta -notmatch [regex]::Escape($FFmpeg.Version)) { throw "$programa responde «$respuesta»" }
    Write-Host $respuesta
}
# Lo que lleva la compilación de FFmpeg (para licenses/LEEME.md y el código que se publica).
Select-String -Path (Join-Path $Licencias 'FFmpeg-README.txt') -Pattern 'x264|version|commit' | Select-Object -First 25 | ForEach-Object { Write-Host $_.Line }
Write-Host "Herramientas listas en $Herramientas"
