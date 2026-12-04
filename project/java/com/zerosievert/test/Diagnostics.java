package com.zerosievert.test;
import android.app.Activity;
import android.content.ClipData;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;
import android.util.Log;
import android.widget.Toast;
import androidx.core.content.FileProvider;
import java.io.*;
public final class Diagnostics {
    private static boolean started;
    static boolean played;
    private static File current,previous;
    public static synchronized void start(final Context context) {
        if(started)return;started=true;
        File dir=new File(context.getFilesDir(),"diagnostics");dir.mkdirs();
        current=new File(dir,"last-run.log");previous=new File(dir,"previous-run.log");
        if(current.isFile()){previous.delete();current.renameTo(previous);}
        final Thread.UncaughtExceptionHandler original=Thread.getDefaultUncaughtExceptionHandler();
        Thread.setDefaultUncaughtExceptionHandler(new Thread.UncaughtExceptionHandler(){
            public void uncaughtException(Thread thread,Throwable error){
                try(PrintWriter out=new PrintWriter(new FileWriter(current,true))){out.println("Java exception on "+thread.getName());error.printStackTrace(out);}catch(IOException ignored){}
                if(original!=null)original.uncaughtException(thread,error);
            }
        });
        Thread logger=new Thread(new Runnable(){public void run(){
            try{
                java.lang.Process process=new ProcessBuilder("logcat","--pid="+android.os.Process.myPid(),"-v","threadtime").redirectErrorStream(true).start();
                try(InputStream in=process.getInputStream();FileOutputStream out=new FileOutputStream(current,true)){
                    byte[] buf=new byte[4096];int n;long total=0;
                    while((n=in.read(buf))>0){out.write(buf,0,n);out.flush();total+=n;if(total>=8L*1024*1024){process.destroy();break;}}
                }
            }catch(IOException error){Log.e("ZSAndroid","Process log unavailable",error);}
        }},"ZS-process-log");logger.setDaemon(true);logger.start();
        Log.i("ZSAndroid","Experimental 0.2.0; Android "+Build.VERSION.RELEASE+"; "+Build.MANUFACTURER+" "+Build.MODEL);
    }
    public static void share(Activity activity){
        start(activity);File source=!played && previous!=null && previous.isFile()?previous:current;
        try{
            File dir=new File(activity.getCacheDir(),"shared-logs");dir.mkdirs();
            File target=new File(dir,"zero-sievert-android.log.txt");
            try(FileOutputStream out=new FileOutputStream(target)){
                out.write(("ZERO Sievert Android experimental 0.2.0\nDevice: "+Build.MANUFACTURER+" "+Build.MODEL+"\nAndroid: "+Build.VERSION.RELEASE+" (API "+Build.VERSION.SDK_INT+")\n\n").getBytes("UTF-8"));
                if(source!=null && source.isFile())try(FileInputStream in=new FileInputStream(source)){byte[] buf=new byte[8192];int n;while((n=in.read(buf))!=-1)out.write(buf,0,n);}
            }
            Uri uri=FileProvider.getUriForFile(activity,activity.getPackageName()+".logs",target);
            Intent intent=new Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_STREAM,uri);
            intent.setClipData(ClipData.newRawUri("Registro",uri));intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            activity.startActivity(Intent.createChooser(intent,"Compartir registro"));
        }catch(Exception error){Log.e("ZSAndroid","Log export failed",error);Toast.makeText(activity,"No se pudo compartir el registro: "+error.getMessage(),Toast.LENGTH_LONG).show();}
    }
}
