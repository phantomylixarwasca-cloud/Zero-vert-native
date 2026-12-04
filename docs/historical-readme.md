# ZERO Sievert Android 0.2.0 Experimental

Proyecto privado de adaptación a Android. Sin sincronización con Steam.

## Preparación

- Incorporar la carpeta `project/` y el workflow de compilación del paquete ZERO-Sievert-Android-0.2-GitHub-Actions.zip.
- Configurar en Settings > Secrets and variables > Actions el secreto `GAME_ARCHIVE_URL` con un enlace HTTPS de descarga directa a una copia legítima y compatible del juego, accesible al runner.
- No subir recursos propietarios ni claves de firma al repositorio. No redistribuir la APK sin autorización.
- Ejecutar el workflow desde Actions una vez que estén disponibles las dependencias.

Estado inicial: repositorio preparado; compilación y funcionamiento en Android pendientes de verificación.
