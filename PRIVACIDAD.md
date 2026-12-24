# Política de privacidad de SharkDown

*Última actualización: 16 de diciembre de 2026*

**En resumen:** SharkDown no recoge datos tuyos. No tiene cuentas, publicidad,
estadísticas de uso ni telemetría, y nunca usa tus cuentas ni las cookies de tu navegador.
Lo que descargas se guarda en tu equipo.

## Lo que SharkDown no hace

- No inicia sesión en ningún sitio ni lee las cookies o las sesiones de tus navegadores.
- No envía a nadie la lista de lo que descargas ni los enlaces que pegas, salvo al propio
  sitio del enlace, que es quien sirve el video.
- No recoge estadísticas de uso, informes de fallos ni identificadores de tu equipo.
- No tiene publicidad ni servicios de análisis.

## Cuándo se conecta a internet

SharkDown solo se conecta en estos casos:

1. **Al leer y descargar un enlace.** Cuando pegas un enlace, SharkDown (a través de su
   motor de descargas) se conecta al sitio de ese enlace para leer el título, la miniatura y
   las calidades, y después para descargar el video o el audio que elijas. Para mostrarte
   la miniatura, SharkDown la pide al servidor de imágenes del propio sitio (solo por
   HTTPS).
2. **Para mantener al día el motor de descargas.** Los sitios cambian a menudo, así que
   cada vez que abres SharkDown (y cuando pulsas «Buscar ahora» en los ajustes) pregunta a
   GitHub (`api.github.com` y `github.com`) por la última versión de su motor de
   descargas y, si hay
   una nueva, la descarga de su repositorio oficial y comprueba su huella SHA-256 antes
   de usarla.
3. **Para buscar versiones nuevas de SharkDown.** Al abrirse (y cuando pulsas «Buscar
   versión nueva» en Ajustes), pregunta a GitHub (`api.github.com`) cuál es la última versión publicada y, si hay una nueva, te avisa.
   Si pulsas «Actualizar», descarga su instalador de GitHub (`github.com`), comprueba su
   huella SHA-256 y lo instala. Sin tu clic no descarga nada.
4. **Al abrir enlaces.** Si pulsas un enlace (GitHub, la página de SharkDown, las
   licencias…), se abre en tu navegador.

En esas conexiones, cada sitio recibe lo que recibe cualquier página web que visitas: tu
dirección IP y datos técnicos de la petición (en las consultas a GitHub, también la
versión de SharkDown que usas). Lo que hagan con esos datos se rige por sus
propias políticas de privacidad. La de GitHub:
<https://docs.github.com/es/site-policy/privacy-policies/github-general-privacy-statement>

## Lo que se guarda en tu equipo

- **Los archivos que descargas**, en la carpeta que elijas (por defecto, `Videos\SharkDown`).
- **Tus ajustes** (idioma, carpeta de descargas, tus carpetas guardadas, descargas a la
  vez y las últimas opciones que elegiste) y la copia actualizada del motor de descargas,
  en la carpeta de datos de la app (`%APPDATA%\KyoSumiVT\SharkDown`).

La lista de descargas solo existe mientras SharkDown está abierto: no se guarda un
historial. Para borrarlo todo, desinstala SharkDown y borra su carpeta de datos.

## La página de descarga

La página de descarga (<https://kyosharkcode.github.io/SharkDown/>) está alojada en GitHub
Pages, consulta la última versión a GitHub y carga sus tipografías de Google Fonts. No usa
cookies ni estadísticas propias.

## Cambios y contacto

Si esta política cambia, se actualizará aquí, con su fecha. Para cualquier duda, abre un
*issue* en <https://github.com/KyoSharkCode/SharkDown/issues>.
