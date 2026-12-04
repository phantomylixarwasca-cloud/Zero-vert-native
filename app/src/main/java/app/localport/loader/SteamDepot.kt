package app.localport.loader

import `in`.dragonbra.javasteam.depotdownloader.DepotDownloader
import `in`.dragonbra.javasteam.depotdownloader.IDownloadListener
import `in`.dragonbra.javasteam.depotdownloader.data.AppItem
import `in`.dragonbra.javasteam.depotdownloader.data.DownloadItem
import `in`.dragonbra.javasteam.steam.handlers.steamapps.License
import `in`.dragonbra.javasteam.steam.steamclient.SteamClient
import java.io.File
import java.io.IOException
import java.util.concurrent.CompletableFuture

internal class SteamDepot(client: SteamClient, licenses: List<License>, directory: File, progress: Content.Status) : AutoCloseable {
    val result = CompletableFuture<Boolean>()
    private val downloader = DepotDownloader(client, licenses, debug = false, useLanCache = false,
        maxDownloads = 3, maxDecompress = 2, maxFileWrites = 1)

    init {
        downloader.addListener(object : IDownloadListener {
            override fun onChunkCompleted(depotId: Int, depotPercentComplete: Float, compressedBytes: Long, uncompressedBytes: Long) {
                progress.show("Descargando desde Steam · ${(100 * depotPercentComplete).toInt().coerceIn(0,100)} %")
            }
            override fun onDownloadCompleted(item: DownloadItem) { result.complete(true) }
            override fun onDownloadFailed(item: DownloadItem, error: Throwable) {
                result.completeExceptionally(IOException("Steam no pudo entregar el depósito a esta cuenta. Comprueba la licencia y la conexión."))
            }
        })
        downloader.add(AppItem(appId = 1782120, installDirectory = directory.absolutePath, branch = "public",
            os = "windows", depot = listOf(1782121), verify = true))
        downloader.finishAdding()
        downloader.getCompletion().whenComplete { _, e ->
            if (e != null) result.completeExceptionally(IOException("Se interrumpió la descarga de Steam."))
            else result.complete(false)
        }
    }
    override fun close() = downloader.close()
}
