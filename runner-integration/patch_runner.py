#!/usr/bin/env python3
from pathlib import Path
import shutil
import sys

root = Path(sys.argv[1]).resolve()
base = root / "android/app/src/main/java/org/gmrunner/app"
shutil.copyfile(Path(__file__).with_name("ZeroZipImport.kt"), base / "ZeroZipImport.kt")

def replace_once(path, old, new):
    s=path.read_text(encoding="utf-8")
    if s.count(old)!=1:
        raise RuntimeError(f"Unexpected upstream source in {path}: {old[:80]!r}")
    path.write_text(s.replace(old,new,1),encoding="utf-8")

launcher=base/"LauncherActivity.kt"
replace_once(launcher, "    var licenses by remember { mutableStateOf(false) }", """    var licenses by remember { mutableStateOf(false) }
    val importScope = rememberCoroutineScope()
    var importing by remember { mutableStateOf(false) }
    val pickZip = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null && !importing) {
            importing = true
            importScope.launch {
                try {
                    withContext(Dispatchers.IO) { ZeroZipImport.import(context, uri) }
                    refreshes++
                    android.widget.Toast.makeText(context, "ZIP importado. Toca el juego para iniciar.", android.widget.Toast.LENGTH_LONG).show()
                } catch (e: Exception) {
                    android.widget.Toast.makeText(context, e.message ?: "Error de importación", android.widget.Toast.LENGTH_LONG).show()
                } finally {
                    importing = false
                }
            }
        }
    }""")
replace_once(launcher, 'title = { Text("gmRunner") }', 'title = { Text("ZERO Sievert") }')
replace_once(launcher, '                    IconButton(onClick = { licenses = true })', '''                    TextButton(enabled = !importing, onClick = { pickZip.launch(arrayOf("*/*")) }) {
                        Text(if (importing) "Importando…" else "Importar ZIP")
                    }
                    IconButton(onClick = { licenses = true })''')
replace_once(launcher, 'Text("No games yet",', 'Text("Importa tu juego ZIP",')
replace_once(launcher, 'Text("Copy each game\'s folder (the one with data.win) into:", textAlign = TextAlign.Center)', 'Text("Pulsa Importar ZIP y selecciona la copia del juego. Después toca su icono para jugar.", textAlign = TextAlign.Center)')
manifest=root/"android/app/src/main/AndroidManifest.xml"
replace_once(manifest, 'android:label="gmRunner"', 'android:label="ZERO Sievert Experimental"')
gradle=root/"android/app/build.gradle"
replace_once(gradle, "applicationId 'org.gmrunner.app'", "applicationId 'com.zerosievert.runner'")
replace_once(gradle, "ndkVersion '26.3.11579264'", "ndkVersion '28.2.13676358'")
print("ZIP integration patches applied")

shutil.copyfile(Path(__file__).with_name("ZeroDiagnostics.kt"), base / "ZeroDiagnostics.kt")
replace_once(launcher, '                    IconButton(onClick = { licenses = true })', '''                    IconButton(onClick = {
                        importScope.launch {
                            val log = withContext(Dispatchers.IO) { ZeroDiagnostics.collect(context) }
                            val clipboard = context.getSystemService(android.content.ClipboardManager::class.java)
                            clipboard.setPrimaryClip(android.content.ClipData.newPlainText("ZERO Sievert log", log))
                            android.widget.Toast.makeText(context, "Diagnóstico copiado. Pégalo en el chat.", android.widget.Toast.LENGTH_LONG).show()
                        }
                    }) { Icon(Icons.Rounded.Info, contentDescription = "Copiar diagnóstico") }
                    IconButton(onClick = { licenses = true })''')
activity=base/"GameActivity.java"
replace_once(activity, '    @Override\n    protected String[] getLibraries()', '''    private void startupLog(String line) {
        try (java.io.FileWriter writer = new java.io.FileWriter(new java.io.File(getFilesDir(), "zero-startup.log"), true)) {
            writer.write(new java.util.Date() + " " + line + "\\n");
        } catch (java.io.IOException ignored) { }
    }

    @Override
    protected void onCreate(android.os.Bundle savedInstanceState) {
        new java.io.File(getFilesDir(), "zero-startup.log").delete();
        startupLog("GameActivity.onCreate");
        Thread.UncaughtExceptionHandler previous = Thread.getDefaultUncaughtExceptionHandler();
        Thread.setDefaultUncaughtExceptionHandler((thread, error) -> {
            startupLog(android.util.Log.getStackTraceString(error));
            if (previous != null) previous.uncaughtException(thread, error);
        });
        try {
            super.onCreate(savedInstanceState);
            startupLog("SDLActivity.onCreate returned");
        } catch (RuntimeException | Error error) {
            startupLog(android.util.Log.getStackTraceString(error));
            throw error;
        }
    }

    @Override
    protected String[] getLibraries()''')
replace_once(activity, '        return new String[] {"SDL2", "main"};', '        startupLog("Loading SDL2 and main");\n        return new String[] {"SDL2", "main"};')
replace_once(activity, '        String game = getIntent().getStringExtra(EXTRA_GAME);', '        String game = getIntent().getStringExtra(EXTRA_GAME);\n        startupLog("Game directory exists: " + (game != null && new java.io.File(game).isDirectory()));')
print("Startup diagnostics integrated")
