# Licencias de los componentes de SharkDown

SharkDown usa estos programas y bibliotecas de otros autores. Se reparten junto al programa
en esta carpeta (`licenses/`), con el texto de cada licencia.

SharkDown es software libre y gratuito bajo la licencia GPL 3.0 (`GPL-3.0.txt`; el archivo
`LICENSE` del repositorio). Su código está en <https://github.com/KyoSharkCode/SharkDown>.
© 2026 KyoSumiVT.

**Marca:** el nombre «SharkDown», el logotipo y el icono (`assets/icons/`) no están
cubiertos por la GPL. Una versión modificada que se reparta debe llevar otro nombre y otro
icono. Ver `MARCA.md` en el repositorio.

## Programas que van en `herramientas\`

SharkDown los usa como programas aparte: los lanza y lee lo que responden.

| Componente | Para qué | Licencia | Texto | Código |
|---|---|---|---|---|
| yt-dlp 2026.12.06 (ejecutable para Windows) | Leer los enlaces y descargar | Unlicense (dominio público); el ejecutable incluye Python y otras bibliotecas con sus licencias | `yt-dlp-Unlicense.txt`, `yt-dlp-THIRD_PARTY_LICENSES.txt` | <https://github.com/yt-dlp/yt-dlp> |
| Deno 2.9.8 | El motor de JavaScript que YouTube exige | MIT | `Deno-MIT.txt` | <https://github.com/denoland/deno> |
| FFmpeg 9.0.2 (`ffmpeg` y `ffprobe`, compilación «essentials» de Gyan Doshi; incluye x264 y otras) | Unir audio y video, convertir y recortar | GPL 3.0 (por x264) | `FFmpeg-LICENSE.txt`, `FFmpeg-README.txt`, `GPL-3.0.txt` | <https://ffmpeg.org/download.html>, <https://github.com/GyanD/codexffmpeg/releases/tag/9.0.2> |

## Bibliotecas dentro de `SharkDown.exe`

Las bibliotecas de Rust con las que está hecho SharkDown (egui y eframe para la ventana,
ureq para las conexiones, image para las miniaturas, entre otras) tienen licencias MIT,
Apache 2.0 y otras compatibles con la GPL 3.0. La lista completa, con el texto de cada
licencia, se genera al compilar cada versión: `crates-rust.html`.

## Notas

- **yt-dlp se actualiza solo:** SharkDown descarga las versiones nuevas desde su
  repositorio oficial y las guarda en `%APPDATA%\KyoSumiVT\SharkDown\herramientas`. Esas
  versiones llevan las mismas licencias.
- **FFmpeg** va como programas (`ffmpeg.exe`, `ffprobe.exe`). La compilación incluye
  componentes GPL, así que se reparte bajo la GPL 3.0. Su configuración completa (todas las
  bibliotecas que incluye) está en `FFmpeg-README.txt`. Ver «Código fuente de FFmpeg».

## Código fuente de FFmpeg

**Junto a cada versión de SharkDown en GitHub Releases** se publica el código fuente de:

| Componente | Versión | Archivo en la versión | Origen |
|---|---|---|---|
| FFmpeg | 9.0.2 | `ffmpeg-9.0.2.tar.xz` | <https://ffmpeg.org/releases/> |
| x264 | r3223 (commit `0480cb05`) | `x264-0480cb05.tar.gz` | <https://code.videolan.org/videolan/x264> |

El resto de bibliotecas de la compilación tienen su código en sus proyectos de origen
(ver `FFmpeg-README.txt`).

Si necesitas el código de algún componente de una versión concreta de SharkDown, pídelo en
<https://github.com/KyoSharkCode/SharkDown/issues>.
