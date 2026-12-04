# ZERO Sievert Android — prueba experimental 0.1

Prototipo para el Samsung Galaxy S23 Ultra con Android 16, preparado a partir de los archivos compartidos por el usuario. **No es una versión oficial ni un port completo. No se ha ejecutado en un teléfono durante esta preparación.**

## Uso

Instala la APK y abre **ZERO Sievert · Prueba**. Pulsa **Jugar** y espera la carga. La prueba ya incluye los datos de esta versión del juego.

Se inicia en modo **MENÚ**: toca y arrastra directamente; Enter permite avanzar y Esc vuelve atrás. `Der.` convierte el siguiente toque en clic derecho. Pulsa MENÚ para pasar a **JUEGO**: palanca WASD a la izquierda, apuntado al tocar o arrastrar sobre el escenario, Disparo para botón izquierdo y Mira para derecho. Tab abre la mochila; vuelve a MENÚ para arrastrar objetos. Las teclas E, F, R, Shift, 1–4, G, J, L y N conservan sus funciones originales, configurables dentro del juego.

Si el juego se cierra, abre la app otra vez y pulsa **Compartir registro**. Se ofrece el registro de la ejecución anterior. El botón Registro durante la partida ofrece la ejecución actual. Solo se captura este proceso, hasta 8 MiB; un cierre abrupto puede omitir las últimas líneas.

Todavía no hay detección automática de menús, importación de otras versiones ZIP, editor de controles, exportación de partidas ni integración de cuentas Steam/Epic. Las partidas que el juego consiga escribir quedan en el almacenamiento privado de esta app. No se garantiza que esta prueba llegue al menú o a una partida sin más ajustes.

## Adaptación

`android-compat.csx` trabaja sobre una copia de `data.win`. Redirige 156 referencias a 117 funciones de las extensiones de Windows a dos stubs locales: retorno `0` o cadena vacía según el tipo declarado. Los servicios no disponibles siempre indican indisponibilidad. Conserva el backend offline `PlatformBackendNull` que ya trae el juego; no simula respuestas satisfactorias de autenticación o propiedad. Elimina las declaraciones de las cinco extensiones Windows para evitar cargar DLL incompatibles.

Las rutas inesperadas que dependan de esas extensiones aún pueden fallar. Se conservan las 368 habitaciones, los 28 shaders con fuentes GLSL ES y los recursos del juego. La APK no incluye EXE, DLL de Windows ni emuladores de tiendas.

El ejecutor mantiene sus clases Java originales. Las clases de `java/com/zerosievert/test/` añaden controles, pantalla inicial y diagnóstico. Los archivos de `compile-stubs/` son declaraciones para compilar: **no se empaquetan**. Los dedos se identifican individualmente y las entradas se liberan al cancelar, cambiar de modo, pausar o perder el foco.

## Reconstrucción

Requiere Linux x86_64, Python 3.11 o posterior, Java 17 y `keytool`. Usa como directorio de trabajo el padre de `project/`.

`prepare.py` descarga las herramientas públicas y el ZIP que el usuario compartió, valida las rutas al extraerlo, excluye ejecutables y DLL y descompila la plantilla. La descarga del juego depende de que el enlace compartido siga disponible. **Preferiblemente coloca tu copia legítima completa** en `game/ZERO Sievert/` (no basta `data.win` para los vídeos y otros recursos externos). Si se detecta `data.win` local, se omite la descarga.

```sh
python3 project/prepare.py
chmod +x tools/utmt/UndertaleModCli
tools/utmt/UndertaleModCli load 'game/ZERO Sievert/data.win' --scripts project/android-compat.csx --output project/game.droid
python3 project/build.py
python3 project/verify_apk.py
```

Esta adaptación se preparó para el `data.win` SHA256 `0b6edb8a24f7cb3d4e863f7156b24d371b5472739f275c088ccb7a122d271bb0`. No debe aplicarse a otra versión sin revisión.

Herramientas y procedencia:

| Elemento | Fuente |
| --- | --- |
| UndertaleModCli 0.9.2.0 | https://github.com/UnderminersTeam/UndertaleModTool/releases/tag/0.9.2.0 |
| Apktool 3.0.3 | https://github.com/iBotPeaches/Apktool/releases/tag/v3.0.3 |
| Plantilla Android | https://github.com/znm2500/GameMaker-Mobiler |
| Eclipse compiler 3.33.0 | https://repo.maven.apache.org/maven2/org/eclipse/jdt/ecj/3.33.0/ |
| API 36 y Build Tools 36 | Descargas oficiales de dl.google.com incluidas en prepare.py |

La plantilla se llama `2024.14.apk`, pero su biblioteca ARM64 coincide en tamaño y CRC32 con el módulo oficial 2026.0.0.23: 14.520.376 bytes y `000dd8f1`. El archivo del juego declara `GM_runtime_version=2026.0.0.23`. La coincidencia no sustituye una prueba de ejecución. No se descifró el módulo oficial protegido.

## Firma y verificación

Identificador: `com.zerosievert.experimental`; versión: `0.1.0-experimental`; ARM64, Android API 26 mínimo y API 36 objetivo. Se usa una **firma de prueba de este proyecto**, ajena a Pokémon Reloaded y a los autores de ZERO Sievert. La clave se conserva por separado; no está en este ZIP. Recompilar sin ella genera otra firma que no puede actualizar esta APK directamente.

La verificación comprueba compilación Java/DEX, integridad del ZIP, ausencia de clases duplicadas o stubs empaquetados, coincidencia de `game.droid`, firma APK v2/v3 y alineación ZIP/ELF de 16 KiB. `build-report.json` y `apk-verification.json` documentan el resultado.

**Pendiente en dispositivo:** instalación, arranque, gráficos, audio, movimiento/apuntado, inventario, partida guardada y vuelta del segundo plano. No confundir comprobación estática con ejecución real.

Este ZIP contiene el código añadido y los scripts de adaptación. No contiene el proyecto fuente original de ZERO Sievert ni el código fuente del ejecutor propietario.

## Estado al recuperar el proyecto (23 octubre 2026)

Este ZIP contiene **código fuente y scripts**, no una APK lista para instalar. No contiene la adaptación `project/game.droid`, el ejecutor Android, dependencias descargadas, ni el material del juego. Las trazas de la preparación anterior solo describen compilación estática en otro entorno; no prueban la ejecución en un Samsung S23 Ultra con Android 16.

En particular, el GameMaker runner incluido como plantilla es de terceros y la compatibilidad con ZERO Sievert en Android **no está confirmada**. No se debe afirmar que el juego es jugable hasta probar una APK en el teléfono.

Para preparar desde Linux con red, conserva la carpeta `project` como en el ZIP, coloca los archivos originales del juego en `game/ZERO Sievert/` o usa la descarga definida en `project/prepare.py`, y ejecuta:

```sh
python3 project/preflight.py --stage sources
python3 project/prepare.py
chmod +x tools/utmt/UndertaleModCli
tools/utmt/UndertaleModCli load 'game/ZERO Sievert/data.win' --scripts project/android-compat.csx --output project/game.droid
python3 project/preflight.py --stage build
python3 project/build.py
python3 project/verify_apk.py
```

El paquete experimental **no implementa importación de ZIP desde la app**. El diseño actual empaca los recursos en el APK durante la compilación; afirmar lo contrario sería incorrecto. Para importación dinámica hay que integrar primero el cargador con el ejecutor nativo.
