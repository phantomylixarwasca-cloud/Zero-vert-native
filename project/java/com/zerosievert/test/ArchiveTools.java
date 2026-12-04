package com.zerosievert.test;

import android.app.Activity;
import android.content.Context;
import android.net.Uri;
import java.io.*;
import java.util.*;
import java.util.zip.*;

/** SAF operations are scoped to private app files. No external storage permission needed. */
final class ArchiveTools {
    private static final long LIMIT=8L*1024*1024*1024;
    private static final int MAX_ENTRIES=50000;
    private static final String MARKER="zs-backup-v1.txt";
    interface Work {String run() throws Exception;}
    static void run(Activity a,Work work){
        android.app.ProgressDialog progress=new android.app.ProgressDialog(a);progress.setMessage("Procesando archivos…");progress.setCancelable(false);progress.show();
        new Thread(()->{String message;try{message=work.run();}catch(Exception e){message="Error: "+e.getMessage();android.util.Log.e("ZSAndroid","Archive operation",e);}final String result=message;a.runOnUiThread(()->{if(!a.isFinishing()){progress.dismiss();new android.app.AlertDialog.Builder(a).setMessage(result).setPositiveButton("Aceptar",null).show();}});},"ZS-archives").start();
    }
    static String safe(String name)throws IOException{
        if(name==null||name.isEmpty()||name.startsWith("/")||name.indexOf('\\')>=0||name.indexOf(':')>=0||name.indexOf('\0')>=0)throw new IOException("Ruta ZIP inválida");
        String n=name.endsWith("/")?name.substring(0,name.length()-1):name;
        for(String part:n.split("/",-1))if(part.isEmpty()||part.equals(".")||part.equals(".."))throw new IOException("Ruta ZIP inválida: "+name);
        return n;
    }
    private static long copy(InputStream in,OutputStream out,long remaining)throws IOException{byte[] b=new byte[65536];long total=0;int n;while((n=in.read(b))!=-1){total+=n;if(total>remaining)throw new IOException("Archivo demasiado grande");if(out!=null)out.write(b,0,n);}return total;}
    private static File below(File root,String name)throws IOException{File f=new File(root,name);if(!f.getCanonicalPath().startsWith(root.getCanonicalPath()+File.separator))throw new IOException("Ruta fuera del directorio");return f;}
    private static boolean allowed(String name){String first=name.split("/")[0];return !first.equals("diagnostics")&&!first.equals("staged-game")&&!first.equals("restore-temp")&&!first.startsWith(".");}
    static String stageGame(Context c,Uri uri)throws IOException{
        File dir=new File(c.getFilesDir(),"staged-game");if(!dir.isDirectory()&&!dir.mkdirs())throw new IOException("No se pudo crear carpeta");File temp=File.createTempFile("import-",".zip",dir);
        try{
            try(InputStream in=c.getContentResolver().openInputStream(uri);OutputStream out=new FileOutputStream(temp)){if(in==null)throw new IOException("No se pudo abrir ZIP");copy(in,out,LIMIT);}
            boolean game=false;int count=0;long total=0;Set<String> names=new HashSet<>();
            try(ZipFile z=new ZipFile(temp)){Enumeration<? extends ZipEntry> entries=z.entries();while(entries.hasMoreElements()){ZipEntry e=entries.nextElement();String name=safe(e.getName());if(!names.add(name)||++count>MAX_ENTRIES)throw new IOException("ZIP duplicado o excesivo");if(e.isDirectory())continue;
                if(name.equals("data.win")||name.endsWith("/data.win"))game=true;
                if(e.getSize()<0||e.getSize()>LIMIT-total)throw new IOException("ZIP demasiado grande");total+=e.getSize();}}
            if(!game)throw new IOException("No contiene data.win");File target=new File(dir,"game.zip");android.system.Os.rename(temp.getAbsolutePath(),target.getAbsolutePath());
            return "ZIP almacenado ("+count+" entradas). No se ha activado: el ejecutor todavía usa los datos incluidos en la APK. Puedes exportarlo y reconstruir desde Linux.";
        }catch(android.system.ErrnoException e){throw new IOException(e);}finally{temp.delete();}
    }
    static String exportStaged(Context c,Uri uri)throws IOException{File f=new File(c.getFilesDir(),"staged-game/game.zip");if(!f.isFile())throw new IOException("No hay ZIP importado");try(InputStream in=new FileInputStream(f);OutputStream out=c.getContentResolver().openOutputStream(uri,"wt")){if(out==null)throw new IOException("No se pudo crear archivo");copy(in,out,LIMIT);}return "ZIP exportado.";}
    private static void addFiles(File root,File file,String prefix,ZipOutputStream out,long[] total,int[] count)throws IOException{
        if(!file.getCanonicalPath().startsWith(root.getCanonicalPath()+File.separator))return;String rel=root.toURI().relativize(file.toURI()).getPath();if(!allowed(rel))return;
        if(file.isDirectory()){File[] kids=file.listFiles();if(kids==null)throw new IOException("No se pudo leer "+file.getName());for(File kid:kids)addFiles(root,kid,prefix,out,total,count);return;}
        if(!file.isFile())return;if(++count[0]>MAX_ENTRIES)throw new IOException("Demasiados archivos");out.putNextEntry(new ZipEntry(prefix+"/"+safe(rel)));try(InputStream in=new FileInputStream(file)){total[0]+=copy(in,out,LIMIT-total[0]);}out.closeEntry();
    }
    static String backup(Context c,Uri uri)throws IOException{
        long[] total={0};int[] count={0};try(OutputStream stream=c.getContentResolver().openOutputStream(uri,"wt")){if(stream==null)throw new IOException("No se pudo abrir destino");try(ZipOutputStream out=new ZipOutputStream(stream)){out.putNextEntry(new ZipEntry(MARKER));out.write("ZERO Sievert private files backup v1\n".getBytes("UTF-8"));out.closeEntry();File[] roots={c.getFilesDir(),c.getExternalFilesDir(null)};String[] names={"internal","external"};for(int i=0;i<roots.length;i++){if(roots[i]==null)continue;File[] children=roots[i].listFiles();if(children!=null)for(File f:children)addFiles(roots[i],f,names[i],out,total,count);}}}
        return "Copia exportada: "+count[0]+" archivos. Incluye archivos privados accesibles; las rutas reales de guardado de GameMaker aún deben comprobarse.";
    }
    private static void deleteTree(File f){if(f.isDirectory()){File[] kids=f.listFiles();if(kids!=null)for(File k:kids)deleteTree(k);}f.delete();}
    static String restore(Context c,Uri uri)throws IOException{
        File temp=new File(c.getCacheDir(),"zs-restore-"+UUID.randomUUID());if(!temp.mkdirs())throw new IOException("No se pudo preparar restauración");int count=0;long total=0;boolean marker=false;Set<String> names=new HashSet<>();ArrayList<String> files=new ArrayList<>();
        try{
            try(InputStream raw=c.getContentResolver().openInputStream(uri)){if(raw==null)throw new IOException("No se pudo leer ZIP");try(ZipInputStream in=new ZipInputStream(raw)){ZipEntry e;while((e=in.getNextEntry())!=null){String name=safe(e.getName());if(!names.add(name)||++count>MAX_ENTRIES)throw new IOException("ZIP duplicado o excesivo");if(name.equals(MARKER)&&!e.isDirectory()){ByteArrayOutputStream data=new ByteArrayOutputStream();copy(in,data,128);marker=data.toString("UTF-8").equals("ZERO Sievert private files backup v1\n");continue;}
                if(e.isDirectory())continue;int slash=name.indexOf('/');if(slash<0||(!name.startsWith("internal/")&&!name.startsWith("external/"))||!allowed(name.substring(slash+1)))throw new IOException("Entrada no permitida: "+name);
                File f=below(temp,name);if(!f.getParentFile().isDirectory()&&!f.getParentFile().mkdirs())throw new IOException("No se pudo crear carpeta");try(OutputStream out=new FileOutputStream(f)){total+=copy(in,out,LIMIT-total);}files.add(name);}}}
            if(!marker)throw new IOException("No es una copia de seguridad de esta aplicación");
            // Verify destinations before modifying any of them. Keep overwritten originals in cache for rollback.
            ArrayList<File> targets=new ArrayList<>();for(String n:files){File root=n.startsWith("internal/")?c.getFilesDir():c.getExternalFilesDir(null);if(root==null)throw new IOException("Almacenamiento externo no disponible");File target=below(root,n.substring(n.indexOf('/')+1));if(target.isDirectory())throw new IOException("Conflicto de directorio: "+n);targets.add(target);}
            File rollback=new File(temp,"rollback");if(!rollback.mkdir())throw new IOException("No se pudo preparar recuperación");int applied=0;
            try{for(int i=0;i<targets.size();i++){File target=targets.get(i);if(!target.getParentFile().isDirectory()&&!target.getParentFile().mkdirs())throw new IOException("No se pudo crear carpeta destino");if(target.exists()){try(InputStream in=new FileInputStream(target);OutputStream out=new FileOutputStream(new File(rollback,""+i))){copy(in,out,LIMIT);}}File staged=File.createTempFile("zs-restore-",".tmp",target.getParentFile());try{try(InputStream in=new FileInputStream(below(temp,files.get(i)));OutputStream out=new FileOutputStream(staged)){copy(in,out,LIMIT);}android.system.Os.rename(staged.getAbsolutePath(),target.getAbsolutePath());applied++;}finally{staged.delete();}}}
            catch(Exception error){boolean recovered=true;for(int i=applied-1;i>=0;i--){File target=targets.get(i),old=new File(rollback,""+i);try{if(old.exists()){try(InputStream in=new FileInputStream(old);OutputStream out=new FileOutputStream(target)){copy(in,out,LIMIT);}}else if(!target.delete())recovered=false;}catch(IOException ignored){recovered=false;}}throw new IOException("Restauración interrumpida; recuperación "+(recovered?"realizada":"incompleta")+": "+error.getMessage(),error);}
            return "Restaurados "+files.size()+" archivos. Comprueba las partidas al iniciar el juego.";
        }finally{deleteTree(temp);}
    }
}
