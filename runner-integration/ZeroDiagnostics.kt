package org.gmrunner.app

import android.app.ActivityManager
import android.content.Context
import android.os.Build
import java.io.File
import java.io.RandomAccessFile
import java.util.Date

object ZeroDiagnostics {
    private const val MAX_BYTES = 131072
    private fun tail(file: File): String = try {
        RandomAccessFile(file,"r").use { r ->
            val n=minOf(r.length(), MAX_BYTES.toLong()).toInt()
            r.seek(r.length()-n)
            val data=ByteArray(n)
            r.readFully(data)
            String(data, Charsets.UTF_8)
        }
    } catch(e:Exception) { "(no disponible: "+e.javaClass.simpleName+")" }
    fun collect(context:Context):String = buildString {
        appendLine("ZERO Sievert - diagnóstico de inicio")
        appendLine("Android "+Build.VERSION.RELEASE+" / API "+Build.VERSION.SDK_INT)
        appendLine("ABI "+Build.SUPPORTED_ABIS.joinToString())
        val logs=listOf(File(Games.root(context),"gmrunner.log"),
            File(context.getExternalFilesDir(null) ?: context.filesDir,"gmrunner.log"),
            File(context.filesDir,"zero-startup.log")).distinct()
        for(f in logs) {
            appendLine("\n--- "+f.name+" ---")
            appendLine(if(f.isFile) tail(f) else "Sin registro")
        }
        if(Build.VERSION.SDK_INT>=30) {
            try {
                val manager=context.getSystemService(ActivityManager::class.java)
                for(exit in manager.getHistoricalProcessExitReasons(context.packageName,0,10)
                        .filter { it.processName.endsWith(":game") }.take(3)) {
                    appendLine("\n--- Salida del proceso ---")
                    appendLine("Fecha: "+Date(exit.timestamp))
                    appendLine("Motivo: "+exit.reason+"; estado: "+exit.status)
                    appendLine("Descripción: "+exit.description)
                    try {
                        exit.traceInputStream?.use { stream ->
                            val bytes=ByteArray(32768)
                            var total=0
                            while(total<bytes.size) {
                                val n=stream.read(bytes,total,bytes.size-total)
                                if(n<=0)break
                                total+=n
                            }
                            if(total>0)appendLine(String(bytes,0,total,Charsets.UTF_8))
                        }
                    } catch(_:Exception) { }
                }
            } catch(e:Exception) { appendLine("Historial no disponible: "+e.message) }
        }
    }
}
