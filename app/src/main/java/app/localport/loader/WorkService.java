package app.localport.loader;

import android.app.*;
import android.content.*;
import android.net.Uri;
import android.os.*;
import java.io.*;
import java.util.*;
import java.util.concurrent.*;
import static app.localport.loader.FilesIO.*;

public final class WorkService extends Service implements SteamSession.Screen {
    static volatile String status="", qr;static volatile boolean busy; static volatile long revision;
    private final ExecutorService executor=Executors.newSingleThreadExecutor(); private volatile Thread worker;
    private NotificationManager notices;
    @Override public void onCreate(){super.onCreate();notices=getSystemService(NotificationManager.class);
        notices.createNotificationChannel(new NotificationChannel("jobs","Importaciones y descargas",NotificationManager.IMPORTANCE_LOW));}
    private Notification notification(String text){
        PendingIntent p=PendingIntent.getActivity(this,0,new Intent(this,LibraryActivity.class),PendingIntent.FLAG_IMMUTABLE);
        return new Notification.Builder(this,"jobs").setSmallIcon(android.R.drawable.stat_sys_download).setContentTitle("LocalPort").setContentText(text).setOnlyAlertOnce(true).setOngoing(true).setContentIntent(p).build();
    }
    private long lastNotice;
    @Override public synchronized void show(String text){if(text.equals(status))return;status=text;revision++;
        if(busy && SystemClock.elapsedRealtime()-lastNotice>1500){lastNotice=SystemClock.elapsedRealtime();notices.notify(7,notification(text));}}
    @Override public synchronized void challenge(String url){qr=url;revision++;if(url!=null)show("Autoriza LocalPort en la aplicación Steam Guard.");}
    @Override public int onStartCommand(Intent i,int flags,int id){
        if(i==null){stopSelf(id);return START_NOT_STICKY;}
        if("cancel".equals(i.getAction())){Thread t=worker;if(t!=null)t.interrupt();return START_NOT_STICKY;}
        if(busy)return START_NOT_STICKY;
        busy=true;status="Preparando…";revision++;startForeground(7,notification(status));
        executor.execute(()->{worker=Thread.currentThread();
            try{operate(i);show("Operación completada.");}
            catch(OutOfMemoryError e){show("Memoria insuficiente para completar la operación.");}
            catch(Exception|LinkageError e){show(e instanceof IOException?e.getMessage():"No se pudo completar la operación ("+e.getClass().getSimpleName()+").");}
            finally{Thread.interrupted();qr=null;worker=null;busy=false;revision++;stopForeground(STOP_FOREGROUND_REMOVE);stopSelf();}});
        return START_NOT_STICKY;
    }
    private void operate(Intent i)throws Exception {
        String op=i.getAction();LocalStore store=new LocalStore(this);Uri uri=i.getData();ContentResolver r=getContentResolver();
        try(LocalStore.Lease lock=store.lock()){
            File work=new File(store.base.getParentFile(),"localport-work");remove(work);directory(work);
            try{
                if("installed-engine".equals(op)){File donor=RuntimeFiles.installedDonor(this);check(donor!=null,"El port de rendimiento no está instalado.");RuntimeFiles.install(this,donor,this);return;}
                if("engine".equals(op)){File donor=new File(getCacheDir(),"engine-source.tmp");
                    try{show("Leyendo el APK de tu motor…");LocalStore.spool(r,uri,donor,600_000_000);RuntimeFiles.install(this,donor,this);}finally{donor.delete();}return;}
                File instance=store.instance(i.getStringExtra("id"));
                check(new File(instance,"name").isFile(),"Instancia no encontrada.");
                switch(op){
                    case "folder": try(Source tree=LocalStore.tree(r,uri)){store.install(instance,tree,this);} break;
                    case "zip": {
                        ArrayList<Uri> documents=i.getParcelableArrayListExtra("documents");
                        if(documents==null || documents.isEmpty())documents=new ArrayList<>(Collections.singletonList(uri));
                        check(documents.size()<=8,"Selecciona como máximo ocho ZIP.");int n=0;List<Source> archives=new ArrayList<>();
                        try{Source all=new Source();for(Uri doc:documents){File zip=new File(work,"archive"+n++);show("Leyendo ZIP "+n+" de "+documents.size()+"…");
                            LocalStore.spool(r,doc,zip,4*GIB);Source part=Source.zip(zip);archives.add(part);
                            for(Map.Entry<String,Source.Open> e:part.files.entrySet())all.put(e.getKey(),e.getValue());}
                            store.install(instance,all,this);
                        }finally{for(Source archive:archives)archive.close();}break;
                    }
                    case "steam": {
                        check(work.getUsableSpace()>=2*GIB,"Se necesitan al menos 2 GiB libres para iniciar la descarga.");
                        File download=directory(new File(work,"steam"));new SteamSession(download,this).fetch();
                        try(Source src=Source.disk(download)){store.install(instance,src,this);}break;
                    }
                    case "delete":store.deleteInstance(instance,work);break;
                    case "verify":store.catalog().verify(store.version(instance),this);break;
                    case "export": {
                        File archive=new File(work,"partidas.zip");try(OutputStream out=new FileOutputStream(archive)){SaveArchive.export(store.saves(instance),out);}
                        try(OutputStream out=r.openOutputStream(uri,"wt");InputStream in=new FileInputStream(archive)){check(out!=null,"No se pudo escribir el ZIP.");copy(in,out,archive.length(),null,null);}break;
                    }
                    case "restore":{File archive=new File(work,"partidas.zip");LocalStore.spool(r,uri,archive,520L<<20);SaveArchive.restore(instance,archive);break;}
                    default:throw fail("Operación desconocida.");
                }
            }finally{remove(work);}
        }
    }
    @Override public void onDestroy(){executor.shutdownNow();super.onDestroy();}
    @Override public IBinder onBind(Intent i){return null;}
    @Override public void onTimeout(int id,int type){Thread t=worker;if(t!=null)t.interrupt();stopSelf();}
}
