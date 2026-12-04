# ZERO Sievert Android — 0.2.0 experimental

Proyecto no oficial; requiere una copia legítima del juego. **Código fuente modificado, no APK compilada.** No se ha ejecutado el juego ni probado en Android. Los logs históricos de 0.1 no describen la nueva versión.

## Funciones añadidas
- Joystick de movimiento WASD y segundo joystick direccional de apuntado (simula cursor; supone jugador centrado). Se conserva el apuntado directo y el multitáctil.
- Editor en pantalla: pulsa Editar, selecciona/arrastra un botón o joystick y ajusta tamaño con +/−. Listo sale del editor. Restaurar restablece el perfil MENÚ o JUEGO. El botón central cambia perfil manualmente. Los botones del propio editor, ajustes y modo permanecen fijos para no perder acceso.
- Ajustes persistentes: sensibilidad, opacidad, segundo joystick, cambio de modo con Tab/Esc, preferencia de 60/90/120 Hz y rendimiento sostenido si el dispositivo lo soporta. Las preferencias de pantalla NO cambian directamente los FPS, resolución o calidad de GameMaker.
- Tab abre el perfil MENÚ desde JUEGO y Tab/Esc retorna al perfil JUEGO. Es una estimación basada en teclas, no detección real de inventario. Si se desincroniza, pulsa el botón de modo manual. No se detectan inventarios abiertos por otros medios.
- Liberaciones JNI pendientes: las teclas y botones liberados cuando el motor no está en Process se envían cuando vuelve a estar listo. Reducción de asignaciones al mover el cursor y lecturas de preferencias al dibujar.
- Importar ZIP mediante selector de Android: valida nombres, presencia de data.win, tamaño y número de entradas, y almacena el archivo privado. Exportar ZIP permite transferirlo a Linux para compilar. No verifica todo el contenido ni lo carga en caliente. El importador Linux sí valida el SHA256 de data.win y los recursos mínimos, rechaza rutas peligrosas, duplicados y versiones distintas, y no extrae ejecutables.
- Copia/restauración ZIP mediante selector Android: archivos bajo getFilesDir y getExternalFilesDir(null), excluyendo diagnóstico y ZIP importado. Restauración valida rutas, formato, límites y prepara reversión de archivos reemplazados ante errores. Cerrar el juego y guardar copia antes de restaurar. No incluye preferencias ni bases de datos fuera de esos directorios. No se conocen todavía las rutas efectivas de guardado del motor; no garantiza recuperar partidas.
- Configuración explícita de SDK mínimo 26 y objetivo 36; versión 0.2.0, versionCode 2. Sin integración Steam/Epic nueva; se conserva backend offline y no se simula autenticación.

## Construcción
Requiere Linux x86_64, Python 3.11+, Java 17, acceso a descargas de herramientas. Desde el directorio que contiene `project/`:

```sh
# Solo si todavía no existe game/ZERO Sievert/:
python3 project/import_game.py /ruta/a/copia-legitima.zip
python3 project/preflight.py --stage sources
python3 project/prepare.py
chmod +x tools/utmt/UndertaleModCli
tools/utmt/UndertaleModCli load 'game/ZERO Sievert/data.win' --scripts project/android-compat.csx --output project/game.droid
python3 project/preflight.py --stage build
python3 project/build.py
python3 project/verify_apk.py
```

La APK esperada es `output/ZERO-Sievert-Android-0.2-experimental.apk`. Usa la clave de firma anterior si quieres actualizar una instalación existente; no se incluye. La versión exacta de data.win compatible se comprueba con SHA256. No se descarga automáticamente el juego desde enlaces antiguos. Las herramientas y plantilla de terceros se descargan mediante prepare.py. La compatibilidad de la plantilla con el juego sigue sin confirmar.

## Verificación y pendientes
`python3 -m unittest discover -s project/tests -v` prueba el importador con recursos sintéticos (no usa datos reales del juego). `python3 -m py_compile project/*.py project/tests/*.py` comprueba sintaxis Python. El analizador de sintaxis de JDK comprobó los 8 archivos Java, incluidos stubs, sin errores. No equivale a compilar con Android SDK.

No hay SDK, runner, data.win, game.droid ni recursos del juego en este ZIP. Faltan: carga dinámica de ZIP, lectura del inventario real, opciones de resolución/texturas/sombras del motor, optimización y medición real de FPS, verificación de partidas, gráficos, sonido, inicio y estabilidad. Deben integrarse o comprobarse con recursos y ejecutor reales. Las notas originales están en README-0.1-historico.md y los archivos *-log.txt son históricos.
