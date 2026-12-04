# LocalPort para Android

Cargador de archivos locales con importador SAF, instancias y cliente de Steam. La pantalla de instalación es nueva. Después de instalar una instancia se abre la interfaz del port de rendimiento con su editor de controles, HUD y renderizador. El proyecto se implementó independientemente de ValDroid.

## Uso en el teléfono

1. Instala LocalPort en Android 11 o posterior. Puede convivir con el port anterior.
2. En **Motor y controles**, toca **Usar motor ya instalado** si tienes la edición de rendimiento compatible. También puedes seleccionar su APK en el teléfono. El cargador comprueba el SHA-256 completo y extrae el runner, la interfaz y sus recursos Android al espacio interno de la aplicación.
3. Abre **Importar carpeta** o **Importar ZIP** y selecciona tu instalación completa de PC con `data.win` y sus recursos. Una sola carpeta contenedora dentro del ZIP es válida. Puedes seleccionar varios ZIP de una misma instalación si mantienen la misma raíz. La alternativa **Descargar con Steam Guard** muestra un QR temporal. Aprueba el acceso en Steam Mobile con una cuenta con licencia del juego. La sesión se descarta al salir del proceso de descarga.
4. Abre **Abrir juego y controles**. Puedes crear, cambiar de nombre, seleccionar y eliminar instancias. Cada instancia tiene su versión instalada y sus propias partidas. Los perfiles M51/X7b, POCO F6 y Base están en el menú de rendimiento del juego. Los porcentajes indican escala de renderizado. Los FPS dependen del dispositivo.
5. Para actualizar, escoge carpeta, ZIP o Steam en la instancia existente. La versión anterior sigue disponible si la candidata falla la comprobación. Las partidas están en un directorio distinto. **Exportar copia ZIP** y **Restaurar desde ZIP** usan el selector de documentos. Restaurar reemplaza las partidas de la instancia seleccionada tras validar el archivo completo. Cierra el juego antes de actualizar o gestionar partidas.

La versión probada del archivo de PC tiene 375.855.256 bytes y SHA-256 `95252ac09897e99ca7f10e40e99d25f5c099e67fa912c0f7cabce73f9a7a7daa`. Se comprueban 581 archivos externos. Un manifiesto de Steam más reciente puede ser incompatible hasta que se incorpore un perfil correspondiente. Una instalación ocupa unos 1,24 GB decimales más partidas. La importación necesita espacio adicional para el ZIP o la descarga temporal.

## Android Studio

Abre la carpeta que contiene `settings.gradle`. Usa JDK 17, Android SDK 36, Python 3 disponible en PATH y el Gradle Wrapper incluido. En Windows ejecuta `gradlew.bat :app:assembleDebug`. En macOS o Linux ejecuta `./gradlew :app:assembleDebug`. El resultado es `app/build/outputs/apk/debug/app-debug.apk`. El servidor de compilación genera y firma una APK de pruebas. Usa tu firma persistente para publicaciones y actualizaciones.

| Componente | Función |
| --- | --- |
| LibraryActivity / WorkService | Bienvenida, SAF, operaciones en primer plano, estado del QR y cancelación |
| LocalStore / Source / Content | Selección de instancias, validación de rutas y hashes, instalación por etapas y cambio atómico de versión |
| Delta / MobileProfiles | Decodificador VCDIFF en Java por ventanas y restauración local de los tres ajustes del port |
| SteamSession / SteamDepot | QR oficial del servidor, lista de licencias, petición del depósito Windows de la rama pública y verificación local |
| SaveArchive | Exportación y restauración de partidas con cambio atómico y límites de extracción |
| RuntimeFiles / GameFactory / HostApplication / HostGLSurfaceView | Importación local con hash fijo, carga de clases y bibliotecas en el proceso del juego, montaje de assets y entrega de rutas al runner |

El archivo `assets/patch.xdelta` usa la tabla estándar de RFC 3284 con ventanas de origen y operaciones COPY/SELF y ADD. El lector Java se limita al perfil que emite `tools/make_patch.py`. Lee el original por bloques y escribe `game.droid` sin cargarlo completo en RAM. Su SHA-256 final es `174bf7d6a0b51b50ba3042824c186f8cffc29d6c20feb112f0e2691f7ccc5840`. Los únicos 11 bytes literales del delta representan cuatro parámetros gráficos. El menú se reconstruye a partir del recurso de PC ya verificado y las tres acciones propias de la interfaz. Se conservan los controles de acceso del contenido de origen.

En `getExternalFilesDir(null)/instances/<UUID>/versions/<UUID>/` quedan los recursos y un ZIP sin compresión que abre el runner. El segundo formato da acceso tanto al cargador nativo como a los medios que necesitan un descriptor de archivo. `current` apunta solo a una versión que ha terminado la verificación. La ruta de partidas se entrega al renderizador independientemente de la versión. Se usa un bloqueo entre procesos mientras el juego está abierto.

## Redistribución

El APK público contiene el código del cargador, el delta, una tabla de huellas y las dependencias del cliente de Steam. OkHttp empaqueta además su lista genérica de sufijos públicos de Internet. La comprobación `python3 tools/audit_apk.py LocalPort.apk` valida las entradas de assets y las bibliotecas nativas del producto. El módulo `stubs` contiene únicamente las firmas de compilación necesarias para enlazar el adaptador.

La copia local del motor admitida tiene SHA-256 `3262eaeeffb45b000cbd90aea74edcbf2143fcdc5743bd455e0d97ef688d5671`. Sus componentes procedentes de la plantilla, incluido `libyoyo.so`, y las texturas de sus controles se incorporan únicamente en el dispositivo que aporta esa copia. La cadena de permisos para redistribuir ese runtime junto al cargador está pendiente de acreditar. Una licencia aplicable del motor y los permisos sobre el contenido del juego son cuestiones distintas.

Los componentes Maven y sus licencias declaradas quedan en `META-INF/localport/components.tsv` dentro del APK. El mismo directorio conserva avisos originales y el texto de las licencias. JavaSteam usa MIT, ZXing usa Apache 2.0, zstd-jni y Zstandard usan licencias BSD y la lista de sufijos de OkHttp se distribuye con MPL 2.0. El soporte de desugaring 2.1.5 incorpora clases de OpenJDK bajo GPLv2 con la excepción Classpath y sus avisos correspondientes. El APK incluye las condiciones y la referencia exacta al código fuente. La compilación no accede a cuentas Steam ni descarga archivos del juego.

- Licencias del runtime GameMaker: https://gamemaker.io/en/legal/gamemaker-runtime-licence-free y https://gamemaker.io/en/legal/gamemaker-runtime-licence-professional
- Depósitos de Steam y acuerdo de cuenta: https://partner.steamgames.com/doc/store/application/depots y https://store.steampowered.com/subscriber_agreement/
- Cliente JavaSteam: https://github.com/Longi94/JavaSteam
