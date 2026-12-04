package org.gmrunner.app

import android.content.Context
import android.net.Uri
import java.io.File
import java.io.IOException
import java.util.UUID
import java.util.zip.ZipFile

/** Imports only data assets from a user-selected local game ZIP. */
object ZeroZipImport {
    private const val LIMIT = 8L * 1024 * 1024 * 1024
    private val extensions = setOf("win","droid","unx","dat","bin","ogg","wav","mp4","json","csv","ui","png","ttf","otf","ini","txt","jpg","jpeg","webp","bmp","xml","fnt","mp3","flac","aac")
    private fun copyLimited(input: java.io.InputStream, file: File, remaining: Long): Long {
        var total=0L
        file.outputStream().use { out ->
            val buf=ByteArray(65536)
            while(true) {
                val n=input.read(buf)
                if(n<0) break
                total+=n
                if(total>remaining) throw IOException("El archivo supera el límite de 8 GiB.")
                out.write(buf,0,n)
            }
        }
        return total
    }
    fun import(context: Context, uri: Uri): File {
        val root=Games.root(context)
        if(!root.isDirectory && !root.mkdirs()) throw IOException("No se puede crear la carpeta de juegos.")
        val tmp=File.createTempFile("zero-import-", ".zip",context.cacheDir)
        val stage=File(root, ".import-"+UUID.randomUUID())
        try {
            if(!stage.mkdir()) throw IOException("No se puede preparar la importación.")
            context.contentResolver.openInputStream(uri)?.use { copyLimited(it,tmp,LIMIT) }
                ?: throw IOException("No se pudo abrir el ZIP.")
            ZipFile(tmp).use { zip ->
                val entries=zip.entries().toList()
                if(entries.size>50000) throw IOException("Demasiados archivos en el ZIP.")
                val seen=HashSet<String>()
                var declared=0L
                for(e in entries) {
                    val name=e.name.trimEnd('/')
                    if(name.isEmpty() || name.startsWith("/") || name.contains('\\') || name.contains(':') ||
                        name.split('/').any { it.isEmpty() || it=="." || it==".." } || !seen.add(name.lowercase()))
                        throw IOException("Ruta o entrada ZIP no válida.")
                    if(!e.isDirectory) {
                        if(e.size<0 || e.size>LIMIT-declared) throw IOException("ZIP demasiado grande.")
                        declared+=e.size
                    }
                }
                val data=entries.filter { !it.isDirectory && it.name.substringAfterLast('/').lowercase() in setOf("data.win","game.droid","game.unx") }
                if(data.size!=1) throw IOException("El ZIP debe contener exactamente un archivo data.win, game.droid o game.unx.")
                val dataEntry=data.single()
                val prefix=dataEntry.name.substringBeforeLast('/',"").let { if(it.isEmpty()) "" else "$it/" }
                var written=0L
                for(e in entries) {
                    if(e.isDirectory || !e.name.startsWith(prefix)) continue
                    var rel=e.name.removePrefix(prefix)
                    if(rel.split('/').any { it.startsWith(".") } || rel.substringAfterLast('/').equals("gmrunner.ini",true)) continue
                    if(rel.substringAfterLast('.', "").lowercase() !in extensions) continue
                    if(e==dataEntry) rel=rel.lowercase()
                    val out=File(stage,rel)
                    if(!out.canonicalPath.startsWith(stage.canonicalPath+File.separator)) throw IOException("Ruta fuera del destino.")
                    if(!out.parentFile!!.isDirectory && !out.parentFile!!.mkdirs()) throw IOException("No se puede crear carpeta.")
                    if(out.exists()) throw IOException("Entrada duplicada.")
                    zip.getInputStream(e).use { written+=copyLimited(it,out,LIMIT-written) }
                }
                val main=File(stage,dataEntry.name.substringAfterLast('/').lowercase())
                val header=ByteArray(4)
                if(!main.isFile || main.inputStream().use { it.read(header) }!=4 || !header.contentEquals(byteArrayOf(70,79,82,77)))
                    throw IOException("Formato GameMaker no reconocido.")
            }
            File(stage,"gmrunner.ini").writeText("title = ZERO Sievert\n")
            var dest=File(root,"ZERO Sievert");var n=2
            while(dest.exists()) { dest=File(root,"ZERO Sievert "+n);n++ }
            if(!stage.renameTo(dest)) throw IOException("No se pudo finalizar la importación.")
            return dest
        } finally {
            tmp.delete()
            stage.deleteRecursively()
        }
    }
}
