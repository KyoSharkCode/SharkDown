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
   (versiones y huellas SHA-256 fijadas), `.github/workflows/build.yml` (al publicar una
   versión en GitHub Releases, añade el instalador, el `.zip` y el código fuente de FFmpeg
   y x264), `src/update.rs` y `licenses/`.
4. **Página de descarga** — `web/` en Marea Nocturna, publicada sola en GitHub Pages
   (`.github/workflows/pages.yml`). *Hecho:* `index.html` (consulta la última versión a
   GitHub), `privacidad.html` y `firma.html`.
5. **SharkTools** — entrada en `catalogo.json` (repo SharkTools) con el `AppId` del
   instalador y los textos en los dos idiomas.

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

## Pendiente de comprobar en Windows

Este entorno de desarrollo no llega a los sitios de video, así que las descargas reales se
prueban en Windows antes de publicar: video, solo audio, conversión a H.264, recorte,
lista de reproducción, cancelar y una pausa larga. De la ventana: el diálogo para elegir
carpeta, «Mostrar archivo», que una segunda copia traiga al frente la primera y la
pregunta al cerrar con descargas en curso. Del instalador: instalar, actualizar encima de
una versión anterior con SharkDown abierto, desinstalar, y que yt-dlp se actualice solo
(en la carpeta de datos) cuando sale una versión nueva.
