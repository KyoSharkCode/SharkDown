# Plan de SharkDown

SharkDown descarga video y audio desde un enlace. Nació de un prototipo (SharkGrab, en
Node.js con una ventana de Edge) que demostró que la idea funcionaba; SharkDown la lleva a
la familia Shark: Rust, interfaz nativa, instalador y SharkTools.

## Decisiones

| Tema | Decisión |
|---|---|
| Nombre | **SharkDown** (SharkGrab era provisional). |
| Tecnología | **Rust + egui**, como SharkTools: un solo `.exe`, sin navegador embebido. El núcleo no dibuja y se prueba sin ventana. |
| Licencia | GPL 3.0, con `MARCA.md`, `PRIVACIDAD.md` y `CONTRIBUTING.md`, como el resto de la familia. Código abierto siempre. |
| Aspecto de la app | Tema **Marea Profunda** (el de SharkCut y SharkTools: grises carbón, la marca solo en acentos). |
| Web | Solo **página de descarga** en Marea Nocturna (GitHub Pages, `web/`). Una web que descargue videos por sí sola no es viable ni deseable (sitio estático, bloqueos del navegador y de los sitios, riesgo legal). |
| Idiomas | Español e inglés, con `tr()`. Por defecto, el idioma de Windows. |
| Herramientas | yt-dlp, Deno y ffmpeg **van dentro del instalador**, en versiones fijas comprobadas con SHA-256. yt-dlp se actualiza solo en la carpeta de datos (`%APPDATA%\KyoSumiVT\SharkDown\herramientas`). |
| Cuentas y cookies | **Ninguna.** No se leen cookies de navegadores ni se inicia sesión: protege a los usuarios aunque el motor se viera comprometido. Se pierden los videos privados, de miembros y con restricción de edad, y se explica en la app. |
| Límite de descargas | **Sin límite diario.** Hasta **3 a la vez, 2 por defecto**. |
| Pausas | En listas: `--sleep-requests 1 --sleep-interval 3 --max-sleep-interval 8`. Reintentos con espera creciente (`--retry-sleep exp=2:60`). Una pausa de **más de 30 s** se avisa en la descarga pausada. |
| Etapa | Sale como versión estable (sin «Acceso anticipado»), después de que Kyo pruebe el instalador con descargas reales. |
| Icono | Base de la familia (cuadro azul abisal con borde de color propio) con un **pez y una flecha hacia abajo**. |
| Actualizaciones | yt-dlp se pone al día solo al abrir. SharkDown busca versión nueva al abrir y con «Buscar versión nueva» (Ajustes → Acerca de); con «Actualizar» descarga su `-Setup.exe`, lo comprueba con el SHA-256 de GitHub y se instala sola. También se actualiza desde SharkTools. |
| Publicación | Kyo crea la etiqueta `vX.Y.Z` sobre `main` y el CI publica la versión. Claude prepara cada cambio en un PR y lo fusiona solo cuando Kyo lo dice. |

## Fases

1. **Cimientos** — documentos de la familia y núcleo en Rust con sus pruebas: argumentos
   de yt-dlp, lectura del progreso, cola con cancelar/reintentar, errores comprensibles,
   ajustes y localización de las herramientas. Integración continua en Linux y Windows.
2. **Interfaz** — ventana egui en Marea Profunda y en dos idiomas: pegar enlace, vista
   previa (miniatura, título, calidades), opciones, cola, ajustes; una sola copia abierta;
   selector de carpeta nativo; aviso de las pausas largas.
3. **Instalador y versión 0.1.0** — Inno Setup (`SharkDown-X.Y.Z-Setup.exe`, para el
   usuario, sin administrador) con `herramientas\` (yt-dlp, Deno, ffmpeg y ffprobe) y
   `licenses\`; código fuente de FFmpeg publicado junto a cada versión (su licencia GPL lo
   exige); actualización automática de yt-dlp; aviso de versión nueva de SharkDown;
   compilación y publicación en GitHub Actions; hueco preparado para la firma (SignPath),
   como en SharkCut. *Hecho:* `installer/SharkDown.iss`, `tools/herramientas.ps1`
   (versiones y huellas SHA-256 fijadas), `.github/workflows/build.yml` (una etiqueta
   `vX.Y.Z` crea la versión con el instalador, el `.zip` y el código fuente de FFmpeg y
   x264), `src/update.rs` (desde la 0.1.2, SharkDown también se actualiza sola) y
   `licenses/`.
4. **Página de descarga** — `web/` en Marea Nocturna, publicada sola en GitHub Pages
   (`.github/workflows/pages.yml`). *Hecho:* `index.html` (consulta la última versión a
   GitHub), `privacidad.html` y `firma.html`.
5. **SharkTools** — entrada en `catalogo.json` (repo SharkTools) con el `AppId` del
   instalador y los textos en los dos idiomas. *Hecho* (desde el repo de SharkTools: la
   entrada y la tabla de su README se cambian allí, no desde aquí).

Las cinco fases están hechas. Después llegó la unificación con las reglas de la familia
(skills `sharktools-familia` y `sharktools-diseno`), en la 0.1.2.

## Cómo se comporta con los sitios

- Cada llamada a yt-dlp lleva `--ignore-config --no-cookies --no-cookies-from-browser`:
  nada de fuera de SharkDown cambia lo que hace.
- El enlace va siempre el último, tras `--`, y solo se aceptan enlaces `http(s)://`.
- La salida de yt-dlp se pide en UTF-8 (`--encoding utf-8`) para que los títulos con
  acentos o emojis lleguen bien en cualquier Windows.
- Si una descarga se cancela, termina yt-dlp con todo lo que lanzó (objetos de trabajo de
  Windows).

## Publicar una versión

1. Subir la versión en `Cargo.toml` (y `Cargo.lock`) y escribir sus novedades en
   `docs/novedades/X.Y.Z.md`.
2. Con todo en `main`, crear la etiqueta `vX.Y.Z` sobre `main`.
3. `build.yml` comprueba que la etiqueta coincide con la versión y que existen sus
   novedades, compila y crea la versión «SharkDown X.Y.Z» en GitHub Releases con las
   novedades como texto, el instalador, el `.zip` y el código fuente de FFmpeg y x264 (unos
   15 minutos). La página de descarga y la actualización automática de SharkDown la
   encuentran en cuanto está.

## Versiones publicadas

- **0.1.0** — primera versión (fases 1 a 4).
- **0.1.1** — videos verticales en su calidad real: la calidad se mide por el lado corto
  (`-S res:N`).
- **0.1.2** — opciones recordadas, carpetas guardadas, portada cuadrada y metadatos en
  el audio, aviso al terminar, actualización propia, carpeta SharkApps, «Acerca de» y la
  unificación con la familia.
- **0.1.3** — YouTube vuelve a funcionar (ver «Lo aprendido»: la carpeta de trabajo).
- **0.1.4** — botón «Buscar versión nueva». Primera actualización automática real,
  desde la 0.1.3, comprobada por Kyo.

## Lo aprendido

- **La carpeta de trabajo del motor.** yt-dlp prueba algunos formatos de YouTube
  escribiendo un archivo temporal en su carpeta de trabajo (`get_output_path('temp')` es
  «.» en Windows sin `-P`). La de SharkDown puede ser `C:\Windows\System32` o
  `Program Files`: en la 0.1.2 todo enlace de YouTube fallaba con «[Errno 13] Permission
  denied». Por eso `process::work_dir()` (`%TEMP%\SharkDown`). En Linux no se reproduce
  sin `--windows-filenames`.
- **Rust estable nuevo.** El CI usa la Rust estable del día, y una versión nueva de Clippy
  puede convertir en error algo que antes pasaba (Rust 1.101 con `bool::then`, que paró
  la etiqueta `v0.1.4`). Antes de pedir una etiqueta: `rustup update stable` y Clippy en
  Linux y para Windows.
- **Una etiqueta que no compila.** Se arregla con un PR. Kyo borra la versión **y** la
  etiqueta (borrar la versión no borra la etiqueta, en https://github.com/KyoSharkCode/SharkDown/tags)
  y la vuelve a crear sobre `main`. Las sesiones de Claude no pueden crear ni borrar
  versiones ni etiquetas.
- **Página de descarga.** Si se fusionan varios PR seguidos, la publicación de Pages
  puede fallar («No artifacts named github-pages»). No se relanza el trabajo fallido
  (daría «Multiple artifacts»): se lanza de nuevo `pages.yml` con *workflow_dispatch*.
- **Videos verticales.** Las calidades se miden por el lado corto, como `res` de yt-dlp;
  filtrar por `height` baja la versión de 480p de un Short.
- **Mensajes de error.** `errors.rs` traduce lo que dice yt-dlp; cuando hay dudas, hace
  falta el error real (ver «Diagnóstico»).

## Diagnóstico en Windows

Este entorno no llega a los sitios de video. Si algo falla en el PC de Kyo, este comando de
PowerShell prueba el componente para YouTube y los dos motores (el instalado y el
actualizado) con un enlace, sin descargar nada; cambiar el enlace por el que falla:

```powershell
$app = @("$env:LOCALAPPDATA\Programs\SharkDown", "$env:ProgramFiles\SharkDown") | Where-Object { Test-Path "$_\SharkDown.exe" } | Select-Object -First 1; $h = "$app\herramientas"; "=== componente"; & "$h\deno.exe" --version; foreach ($y in @("$h\yt-dlp.exe", "$env:APPDATA\KyoSumiVT\SharkDown\herramientas\yt-dlp.exe")) { if (Test-Path $y) { "=== $y"; & $y --version; & $y --ignore-config --no-cookies --ffmpeg-location $h --js-runtimes "deno:$h\deno.exe" --simulate --no-playlist -- "https://www.youtube.com/watch?v=CEJm5_Rj8VY" 2>&1 | Select-Object -Last 8 } }
```

## Comprobado en Windows

Por Kyo, con la app instalada para todos (`C:\Program Files\SharkDown`): leer y descargar
de YouTube (desde la 0.1.3) y de TikTok, carpetas guardadas en otra unidad, instalar
encima de una versión anterior, actualizar desde SharkTools y la actualización automática
de la 0.1.3 a la 0.1.4.

## Pendiente de comprobar en Windows

Descargas: solo audio con su portada, conversión a H.264, recorte, lista de reproducción,
cancelar y una pausa larga. Ventana: el diálogo para elegir carpeta, «Mostrar archivo»,
que una segunda copia traiga al frente la primera, la pregunta al cerrar con descargas en
curso (con su velo) y el parpadeo de la barra de tareas al terminar. Instalador: la
carpeta SharkApps del menú Inicio sin el acceso antiguo, y desinstalar.

## Ideas para más adelante

Propuestas que Kyo aún no ha pedido: capítulos dentro del video, subtítulos opcionales
(`.srt`), pegar varios enlaces a la vez, «Abrir en SharkCut» al terminar (requiere cambios
en SharkCut), activar la firma con SignPath (docs/FIRMA.md) y, cuando la familia pase a
seis idiomas, las tablas de traducción que se diseñen primero en SharkTools.
