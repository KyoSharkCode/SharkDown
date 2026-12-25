# SharkDown

App de escritorio para Windows, gratuita y libre (GPL 3.0), que descarga video y audio
desde un enlace; la desarrolla KyoSumiVT y es parte de la familia Shark (SharkCut,
SharkTools…). El plan y las decisiones están en docs/PLAN.md: léelo antes de proponer
cambios grandes.

Las reglas comunes de la familia están en las skills **sharktools-familia** y
**sharktools-diseno**: cárgalas antes de cambiar documentos, web, instalador o interfaz.
Si este archivo y una skill se contradicen, gana la skill y se corrige este archivo.

## Stack
- Rust (edición 2021). Interfaz con egui/eframe, como SharkTools (fase 2).
- Motor: yt-dlp como programa externo, con Deno (YouTube lo exige) y ffmpeg/ffprobe.
  Los tres van en `herramientas\` junto a `SharkDown.exe`; yt-dlp se actualiza en
  `%APPDATA%\KyoSumiVT\SharkDown\herramientas` y esa copia tiene preferencia.
- Pruebas: `cargo test`, con un yt-dlp simulado (`examples/mock_ytdlp.rs`; `cargo test`
  compila los ejemplos y `tests/downloads.rs` lo busca en `target/<perfil>/examples`).

## Arquitectura (src/)
- El núcleo no dibuja y se prueba sin ventana:
  - `request.rs`: lo que pide el usuario (`Request`, `Mode`, `Quality`…) y los argumentos
    de yt-dlp (`common_args`, `info_args`, `download_args`).
  - `clip.rs`: tiempos «desde/hasta» y `--download-sections`.
  - `progress.rs`: lee la salida de yt-dlp (plantillas `SDP|`, `SDPP|`, `SDFILE|` y sus
    mensajes de listas, formatos y pausas «Sleeping N seconds»).
  - `job.rs`: una descarga, su estado, el porcentaje y el aviso de pausa larga (> 30 s).
  - `downloads.rs`: la cola (hasta N a la vez), hilos que siguen cada proceso, cancelar,
    reintentar, quitar; `fetch_info` y `ytdlp_version`.
  - `process.rs`: lanzar programas sin consola y terminarlos con todo lo que lanzaron
    (objetos de trabajo en Windows). Arrancan en `process::work_dir()` (`%TEMP%\SharkDown`):
    yt-dlp escribe archivos de prueba en su carpeta de trabajo, y la de SharkDown puede
    ser `C:\Windows\System32` o `Program Files` (fallo de la 0.1.2 con YouTube).
  - `errors.rs`: errores de yt-dlp → mensajes comprensibles en los dos idiomas.
  - `info.rs`: el JSON de `--dump-single-json`.
  - `settings.rs` (`ajustes.txt`, clave=valor), `paths.rs`, `tools.rs`, `i18n.rs`.
  - `net.rs`: HTTPS con ureq (límite de tamaño, descarga a `.parcial` y comprobación
    SHA-256). `update.rs`: yt-dlp al día al abrir (desde sus releases, con
    `SHA2-256SUMS`; si está en uso, queda como `.nuevo` hasta el próximo arranque) y la
    actualización propia: con «Actualizar», el `-Setup.exe` de la release, comprobado con
    el `digest` SHA-256 de GitHub, se descarga en `<datos>\actualizacion` y se instala en
    silencio (solo en una copia instalada, con `unins000.exe` al lado; la portable va a la
    web). La versión nueva se busca al abrir y con «Buscar versión nueva» (Ajustes → Acerca
    de), por si SharkDown pasa mucho tiempo abierta. `version.rs`: comparar versiones. `SHARKDOWN_SERVIDOR`
    apunta ambas a un servidor local en `tests/update.rs`.
- La ventana (binario `SharkDown`, eframe/egui como SharkTools):
  - `main.rs`: una sola copia, icono y tamaño de la ventana.
  - `app.rs`: página principal (enlace, vista previa, opciones, cola) y ajustes; busca la
    información del enlace 500 ms después de dejar de escribir, en otro hilo.
  - `theme.rs` y `widgets.rs`: copiados de SharkTools (Marea Profunda).
  - `shell.rs`: una sola copia (mutex y evento), carpeta con el diálogo de Windows,
    mostrar archivos en el Explorador, portapapeles.
  - `thumbnails.rs`: miniaturas por HTTPS, con límite de tamaño.

## Reparto (fase 3) y web (fase 4)
- `tools/herramientas.ps1`: versiones y SHA-256 fijados de yt-dlp, Deno y FFmpeg; al
  cambiar FFmpeg, cambiar también `FFMPEG_*`/`X264_COMMIT` de `build.yml` y
  `licenses/LEEME.md`.
- `installer/SharkDown.iss` (Inno Setup, por usuario; el `AppId` no cambia nunca). El
  acceso directo va en la carpeta «SharkApps» del menú Inicio (`{group}`), y se borra el
  suelto que dejaban las versiones anteriores a la 0.1.2.
- `.github/workflows/build.yml`: con una etiqueta `vX.Y.Z` (igual a la de `Cargo.toml`)
  crea la versión «SharkDown X.Y.Z» en GitHub Releases (`softprops/action-gh-release`) con
  `docs/novedades/X.Y.Z.md` como texto, el instalador, el `.zip` y las fuentes de
  FFmpeg/x264. Firma con SignPath solo si está configurado (docs/FIRMA.md). `cargo about` genera
  `licenses/crates-rust.html` (`about.toml`, `tools/licencias/crates.hbs`).
- `web/` (Marea Nocturna, como SharkCut) se publica con `.github/workflows/pages.yml`.
  Todo va en español e inglés (`.es`/`.en`, botón ES/EN, `?lang=en`); las páginas hermanas
  usan `idioma.js` y `texto.css` de SharkCut, y los enlaces `enlace-idioma` conservan el
  idioma. `web/privacidad.html` repite `PRIVACIDAD.md`: cambiar los dos a la vez.
- Novedades de cada versión: `docs/novedades/X.Y.Z.md`.

## Reglas
- Sin cuentas ni cookies: nunca `--cookies`, `--cookies-from-browser`, `--username` ni
  nada que lea sesiones del navegador. Es una decisión del proyecto (docs/PLAN.md).
- Todo lo que llega a yt-dlp sale de listas cerradas o se valida, y el enlace va el último,
  tras `--`.
- Sin límite diario de descargas; máximo 3 a la vez (2 por defecto).
- Textos de la interfaz siempre en los dos idiomas: `tr("…", "…")` o `trf`. Los
  comentarios del código, en inglés, como en SharkTools.
- Estilo visual de la app: tema «Marea Profunda» (el `theme.rs` de SharkTools copia los
  valores del `Theme.qml` de SharkCut): texto 13/11/18, botones de `ALTO_BOTON` (30),
  radio 6 (4 en menús), `VELO` tras los diálogos. La web usa la marca Marea Nocturna.
- En la interfaz y en la web no se nombran yt-dlp, Deno ni FFmpeg: se describe lo que
  hacen («el motor de descargas»…). Se acreditan en «Acerca de» (Ajustes) y en `licenses/`.
- En textos públicos no se nombran otros programas de descarga ni se da a entender
  relación con ningún sitio web.
- No se copia código ni recursos de productos de pago.
- Ko-fi (https://ko-fi.com/kyosumi) solo en la web de descarga, en la sección «Apoya
  SharkDown 💛»: nunca en la app ni en el README (skill sharktools-familia, §5).
- Respetar las fases del plan; no adelantar funciones de fases posteriores.
- Los tests no usan internet.

## Cómo trabajamos
- Kyo idea, diseña y prueba en Windows; Claude programa. Cada cambio va en un PR y se
  fusiona solo cuando Kyo lo dice. Kyo crea la etiqueta `vX.Y.Z` sobre `main`: las
  sesiones de Claude no pueden crear ni borrar versiones ni etiquetas.
- Antes de pedir una etiqueta: `rustup update stable`, Clippy en Linux y para Windows y
  `cargo test` (el CI usa la Rust estable del día).
- Historial de versiones, lo aprendido (la carpeta de trabajo de System32, Rust nuevo,
  etiquetas que no compilan, Pages), el diagnóstico en Windows con PowerShell y lo que
  falta por comprobar: docs/PLAN.md.

## Comandos
- cargo test
- Abrir la ventana sin internet: una carpeta con `examples/mock_ytdlp` copiado como
  `yt-dlp` (y `deno`, `ffmpeg`, `ffprobe` con cualquier contenido), y
  `SHARKDOWN_HERRAMIENTAS=<carpeta> SHARKDOWN_DATOS=<otra> cargo run`. Enlaces del simulado:
  `…/watch?v=1`, `…/shorts/1` (vertical), `…/slow`, `…/pause` (con `SHARKDOWN_MOCK_PAUSA_MS`), `…/fail`,
  `…/playlist?list=1`.
- cargo clippy --all-targets
- Comprobar que compila para Windows desde Linux:
  rustup target add x86_64-pc-windows-gnu && cargo clippy --target x86_64-pc-windows-gnu --all-targets
