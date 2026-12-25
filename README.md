# SharkDown

Descarga video y audio desde un enlace, sin cuentas. Una app de la familia Shark para
Windows, gratuita y de código abierto, escrita en Rust (sin navegador embebido: se compila a
un único `SharkDown.exe`).

**[Descargar SharkDown](https://kyosharkcode.github.io/SharkDown/)** ·
[Todas las versiones](https://github.com/KyoSharkCode/SharkDown/releases) ·
[Reportar un error o proponer una idea](https://github.com/KyoSharkCode/SharkDown/issues)

## Qué hace

- **Pega un enlace y listo.** Antes de descargar ves la miniatura, el título, la duración
  y las calidades disponibles. Funciona con YouTube y con muchos otros sitios de video.
- **Video o solo audio.** Video hasta 4K (o la calidad que elijas) en MP4 o MKV, en
  horizontal o en vertical, o solo el audio en MP3, M4A, WAV u OPUS. El audio lleva su
  portada (cuadrada) y sus datos: título, artista, fecha y, en las listas, álbum y número
  de pista. El video lleva su miniatura.
- **Listo para tu editor.** Conversión opcional a MP4 H.264 para los editores que no
  abren VP9 o AV1 (lo que sirven los sitios por encima de 1080p).
- **Solo el fragmento que necesitas.** Indica desde y hasta qué minuto y se descarga
  solo ese trozo.
- **Listas de reproducción y cola.** Hasta 3 descargas a la vez (2 por defecto), con
  cancelar y reintentar. En las listas hace pausas breves entre video y video para no
  saturar al sitio; si una pausa pasa de 30 segundos, te avisa.
- **A tu manera.** Recuerda las opciones que usaste la última vez y guarda tus carpetas
  de descarga para cambiar entre ellas con un clic. Cuando terminan las descargas, su
  botón en la barra de tareas parpadea si estabas en otra ventana.
- **Funciona nada más instalar.** El instalador trae todo lo necesario y el motor de
  descargas se mantiene al día solo. Cuando sale una versión nueva de SharkDown, se
  actualiza con un clic, sin pasar por la web.
- **En español y en inglés.** Por defecto, el idioma de Windows; se cambia en Ajustes.

## Sin cuentas, a propósito

SharkDown nunca inicia sesión ni usa las cookies de tu navegador. Así no pone en riesgo
tus cuentas, pero significa que **no descarga videos privados, solo para miembros ni con
restricción de edad**.

## Uso responsable

SharkDown está pensado para contenido propio, con licencia libre (Creative Commons,
dominio público) o con permiso de su autor. Respeta los derechos de autor y las
condiciones de cada sitio. SharkDown no elude DRM ni protecciones anticopia, y no está
afiliado a YouTube ni a ningún otro sitio.

## Requisitos e instalación

Windows 10 u 11 de 64 bits. Descarga `SharkDown-X.Y.Z-Setup.exe` desde la
[página de descarga](https://kyosharkcode.github.io/SharkDown/) y ejecútalo; no pide
permisos de administrador, y queda en la carpeta **SharkApps** del menú Inicio. También
hay una versión portable (`.zip`) que no se instala. Si Windows avisa («Windows protegió tu
PC»), pulsa **Más información → Ejecutar de todas formas**: aún no tiene firma digital.

## Preguntas frecuentes

**Me dice que compruebe que no soy un robot.** Es un bloqueo temporal del sitio cuando
recibe muchas peticiones. Espera unos minutos o cambia de red. SharkDown no usa cuentas,
así que no lo salta iniciando sesión.

**Mi editor no abre el video.** Por encima de 1080p muchos sitios solo ofrecen VP9 o AV1.
Activa *Convertir a H.264 para editores*.

**Una descarga dejó de funcionar de un día para otro.** Casi siempre es un cambio en el
sitio. SharkDown actualiza su motor solo; espera un poco y vuelve a intentarlo.

## ¿Quién es KyoSumi?

Soy Kyo Sumi, una tiburoncita VTuber 🦈 que hace directos en Twitch y Kick como KyoSumiVT,
además de videos para YouTube y TikTok. En mis streams hay de todo: League of Legends,
Zenless Zone Zero, partidas multijugador con la comunidad y los lanzamientos del momento.

Fuera de cámara creo videojuegos y herramientas. Casi todas mis apps nacieron de algo que yo
misma necesitaba como creadora de contenido y que no encontraba como quería, así que me puse
a hacerlas. No soy desarrolladora: las ideo, las diseño y las pruebo, y están hechas con
inteligencia artificial, con la ayuda de Zoe (Claude, de Anthropic). Así nació SharkTools,
una familia de apps creadas con cariño para que crear sea más fácil, más rápido y más
divertido.

Cada app se puede descargar por separado o todas juntas en la suite SharkTools. El código es
abierto: puedes revisarlo y, si algo falla, contármelo en un *issue*. Si quieres saludarme,
me encuentras en directo como KyoSumiVT. ¡Bienvenid@ a la manada! 💙

## Privacidad

No recoge datos: no hay cuentas, publicidad ni telemetría. Solo se conecta a los sitios de
los enlaces que pegas y a GitHub, para mantener al día su motor y buscar versiones nuevas.
Ver [PRIVACIDAD.md](PRIVACIDAD.md).

## Desarrollo

```bash
cargo test
```

- `src/` — el núcleo (`request`, `clip`, `progress`, `job`, `downloads`, `process`,
  `errors`, `info`, `settings`, `tools`, `net`, `update`) no dibuja nada y se prueba sin
  ventana, con un yt-dlp simulado (`examples/mock_ytdlp.rs`) y un servidor local que
  responde como GitHub, sin usar internet. La ventana está en `app.rs`, `theme.rs` y
  `widgets.rs`.
- Cada texto se escribe donde se usa, en los dos idiomas: `tr("Descargar", "Download")`
  (`i18n.rs`).
- `SHARKDOWN_HERRAMIENTAS=<carpeta>` hace que SharkDown use yt-dlp, Deno y ffmpeg de esa
  carpeta; `SHARKDOWN_DATOS=<carpeta>`, otra carpeta de datos.
- En Windows, `pwsh tools\herramientas.ps1 -Destino target\debug` descarga las
  herramientas (con sus huellas comprobadas) para probar con `cargo run`.
- `installer/` (Inno Setup) y `.github/workflows/build.yml` arman y publican cada versión;
  `web/` es la página de descarga.
- El plan y las decisiones del proyecto están en [docs/PLAN.md](docs/PLAN.md).

### Publicar una versión

1. Sube la versión en `Cargo.toml` (y `Cargo.lock`) y escribe sus novedades en
   `docs/novedades/X.Y.Z.md`.
2. Con todo en `main`, crea la etiqueta `vX.Y.Z` sobre `main`.
3. La compilación comprueba que la etiqueta coincide con la versión y crea la versión
   «SharkDown X.Y.Z» en GitHub Releases, con sus novedades, `SharkDown-X.Y.Z-Setup.exe`,
   `SharkDown-X.Y.Z-Windows.zip` y el código fuente de FFmpeg y x264. La página de descarga
   y la actualización automática de SharkDown la encuentran ahí.

## Licencia

SharkDown es software libre bajo la licencia GPL 3.0 (ver [LICENSE](LICENSE)). El nombre
«SharkDown», el logotipo y el icono **no** están cubiertos por la GPL: ver
[MARCA.md](MARCA.md). Los componentes de otros autores (yt-dlp, Deno, FFmpeg) tienen sus
propias licencias: ver [licenses/LEEME.md](licenses/LEEME.md).
