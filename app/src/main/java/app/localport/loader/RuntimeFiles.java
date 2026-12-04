package app.localport.loader;

import android.content.Context;
import android.graphics.Bitmap;
import java.io.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;
import java.util.zip.*;
import static app.localport.loader.FilesIO.*;

/** Imports only a known, user-supplied engine. Game content from this APK is never installed. */
final class RuntimeFiles {
    static final String PIN="3262eaeeffb45b000cbd90aea74edcbf2143fcdc5743bd455e0d97ef688d5671";
    static File home(Context c){return new File(c.getNoBackupFilesDir(),"engine-v1");}
    static File installedDonor(Context c){
        try { return new File(c.getPackageManager().getApplicationInfo("com.zerosievert.mobilerender",0).sourceDir); }
        catch(android.content.pm.PackageManager.NameNotFoundException e){return null;}
    }
    static boolean ready(Context c){return new File(home(c),"ready").isFile();}
    private static void library(ZipFile z,String entry,File out) throws IOException {
        try(InputStream in=z.getInputStream(z.getEntry(entry));FileOutputStream dest=new FileOutputStream(out)){
            check(out.setReadOnly(),"No se pudo proteger el componente.");copy(in,dest,32L<<20,null,null);dest.getFD().sync();
        }
    }
    private static void dex(ZipFile z,String entry,File out) throws IOException {
        try(FileOutputStream dest=new FileOutputStream(out);ZipOutputStream jar=new ZipOutputStream(dest);InputStream in=z.getInputStream(z.getEntry(entry))){
            check(out.setReadOnly(),"No se pudo proteger el componente.");jar.putNextEntry(new ZipEntry("classes.dex"));copy(in,jar,32L<<20,null,null);jar.closeEntry();
        }
    }
    private static byte[] layout(byte[] bytes)throws IOException {
        byte[] a="com.company.game.DemoGLSurfaceView".getBytes(StandardCharsets.US_ASCII), b="com.company.game.HostGLSurfaceView".getBytes(StandardCharsets.US_ASCII);
        int hits=0;for(int i=0;i<=bytes.length-a.length;i++){int j=0;while(j<a.length && bytes[i+j]==a[j])j++;
            if(j==a.length){System.arraycopy(b,0,bytes,i,b.length);hits++;}}check(hits==1,"El diseño del motor no es compatible.");return bytes;
    }
    private static void zipEntry(ZipOutputStream out,String name,byte[] bytes)throws IOException {
        CRC32 crc=new CRC32();crc.update(bytes);ZipEntry e=new ZipEntry(name);e.setMethod(ZipEntry.STORED);e.setCrc(crc.getValue());e.setSize(bytes.length);e.setCompressedSize(bytes.length);
        out.putNextEntry(e);out.write(bytes);out.closeEntry();
    }
    static void install(Context c,File donor,Content.Status status)throws IOException{
        status.show("Verificando el motor y los controles locales…");check(PIN.equals(digest(donor)),"El APK elegido no corresponde al motor compatible del port de rendimiento.");
        if(ready(c))return; File stage=new File(c.getNoBackupFilesDir(),"engine-import");remove(stage);directory(stage);
        try(ZipFile z=new ZipFile(donor)){
            File libs=directory(new File(stage,"lib"));for(String n:new String[]{"libyoyo.so","libzs_frame_meter.so"})library(z,"lib/arm64-v8a/"+n,new File(libs,n));
            dex(z,"classes.dex",new File(stage,"engine.jar"));dex(z,"classes2.dex",new File(stage,"controls.jar"));
            try(ZipOutputStream out=new ZipOutputStream(new FileOutputStream(new File(stage,"resources.apk")))){
                for(Enumeration<? extends ZipEntry> e=z.entries();e.hasMoreElements();){ZipEntry i=e.nextElement();String n=i.getName();
                    if(i.isDirectory() || !(n.equals("resources.arsc")||n.startsWith("res/")||n.equals("assets/options.ini"))) continue;
                    try(InputStream in=z.getInputStream(i);ByteArrayOutputStream mem=new ByteArrayOutputStream()){
                        copy(in,mem,16L<<20,null,null);byte[] bytes=mem.toByteArray();zipEntry(out,n,n.equals("res/layout/main.xml")?layout(bytes):bytes);}
                }
                Bitmap image=Bitmap.createBitmap(8,8,Bitmap.Config.ARGB_8888);image.eraseColor(0xff11171a);
                ByteArrayOutputStream png=new ByteArrayOutputStream();image.compress(Bitmap.CompressFormat.PNG,100,png);image.recycle();
                zipEntry(out,"assets/splash.png",png.toByteArray());zipEntry(out,"assets/portrait_splash.png",png.toByteArray());
            }
            write(new File(stage,"ready"),PIN);Files.move(stage.toPath(),home(c).toPath(),StandardCopyOption.ATOMIC_MOVE);
        }finally{remove(stage);}
    }
}
