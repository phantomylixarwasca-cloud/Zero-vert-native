package app.localport.loader;

import android.content.Context;
import android.content.ContentResolver;
import android.database.Cursor;
import android.net.Uri;
import android.provider.DocumentsContract;
import java.io.*;
import java.nio.channels.*;
import java.nio.file.*;
import java.util.*;
import static app.localport.loader.FilesIO.*;

final class LocalStore {
    final Context context;
    final File base, control;
    LocalStore(Context c) throws IOException {
        context=c;File external=c.getExternalFilesDir(null);
        check(external!=null,"El almacenamiento de la aplicación no está disponible.");
        base=directory(new File(external,"instances")); control=directory(new File(c.getNoBackupFilesDir(),"localport"));
    }
    File instance(String id) throws IOException { return new File(base,uuid(id)); }
    File version(File instance) throws IOException { return new File(new File(instance,"versions"),uuid(read(new File(instance,"current")))); }
    File saves(File instance) throws IOException { return new File(new File(instance,"saves"),uuid(read(new File(instance,"save-current")))); }
    List<File> list() {
        List<File> a=new ArrayList<>();File[] fs=base.listFiles();if(fs!=null) for(File f:fs) if(new File(f,"name").isFile())a.add(f);
        a.sort(Comparator.comparing(File::getName));return a;
    }
    String create(String name) throws IOException {
        String id=id(); File f=directory(instance(id)); boolean ok=false;
        try {String saves=id();directory(new File(new File(f,"saves"),saves));write(new File(f,"save-current"),saves);rename(f,name);ok=true;return id;}
        finally { if(!ok)remove(f); }
    }
    void rename(File f,String name) throws IOException {
        name=name.trim();check(!name.isEmpty() && name.length()<=64 && name.chars().noneMatch(c->c<32),"Usa un nombre de 1 a 64 caracteres.");write(new File(f,"name"),name);
    }
    void deleteInstance(File inst, File work) throws IOException {
        check(new File(inst,"name").isFile(),"Instancia no encontrada.");
        if(list().size()==1)create("Principal");
        File trash=new File(work,"removed-instance");
        Files.move(inst.toPath(),trash.toPath(),StandardCopyOption.ATOMIC_MOVE);
        remove(trash);
    }
    static class Lease implements AutoCloseable {
        final RandomAccessFile file;final FileLock lock;
        Lease(File f) throws IOException { file=new RandomAccessFile(f,"rw");try {
            lock=file.getChannel().tryLock(); check(lock!=null,"Cierra el juego antes de modificar o cambiar la instancia.");
        }catch(OverlappingFileLockException e){ file.close();throw fail("La instancia está ocupada."); }
        catch(IOException e){file.close();throw e;} }
        public void close() throws IOException {try{lock.release();}finally{file.close();}}
    }
    Lease lock() throws IOException { return new Lease(new File(control,"use.lock")); }
    void install(File inst,Source src,Content.Status progress) throws IOException {
        File versions=directory(new File(inst,"versions"));File current=new File(inst,"current");
        cleanExcept(versions,current.isFile()?read(current):""); String id=id();File stage=directory(new File(versions,id));
        boolean ok=false;try(InputStream patch=context.getAssets().open("patch.xdelta")){
            catalog().install(src,stage,patch,progress);write(current,id);ok=true;cleanExcept(versions,id);
        }finally{if(!ok)remove(stage);}
    }
    Content catalog() throws IOException {return new Content(Content.class.getResourceAsStream("/game-catalog.tsv"));}
    void prepareLaunch(File inst) throws IOException {
        check(RuntimeFiles.ready(context),"Selecciona primero el motor local compatible.");
        File v=version(inst);check(new File(v,"content.pack").isFile() && new File(v,"assets/game.droid").length()==Content.LENGTH,"Instala o repara los archivos de esta instancia.");
        check(Arrays.asList(android.os.Build.SUPPORTED_ABIS).contains("arm64-v8a"),"Este motor necesita Android ARM64.");
        write(new File(control,"launch"),inst.getName());
    }
    static Source tree(ContentResolver r,Uri uri) throws IOException {
        Source s=new Source();descend(r,uri,DocumentsContract.getTreeDocumentId(uri),"",s,new HashSet<>());return s;
    }
    private static void descend(ContentResolver r,Uri tree,String parent,String prefix,Source out,Set<String> visited) throws IOException {
        check(visited.size()<40000 && visited.add(parent),"Carpeta cíclica o demasiado grande.");
        String[] cols={DocumentsContract.Document.COLUMN_DOCUMENT_ID,DocumentsContract.Document.COLUMN_DISPLAY_NAME,DocumentsContract.Document.COLUMN_MIME_TYPE};
        Uri list=DocumentsContract.buildChildDocumentsUriUsingTree(tree,parent);
        try(Cursor c=r.query(list,cols,null,null,null)){
            check(c!=null,"No se pudo leer la carpeta elegida.");
            while(c.moveToNext()){running();String id=c.getString(0), p=prefix+segment(c.getString(1));
                if(DocumentsContract.Document.MIME_TYPE_DIR.equals(c.getString(2))){out.put(p,null);descend(r,tree,id,p+"/",out,visited);}
                else {Uri file=DocumentsContract.buildDocumentUriUsingTree(tree,id);out.put(p,()->input(r,file));}}
        }
    }
    static InputStream input(ContentResolver r,Uri u) throws IOException {InputStream in=r.openInputStream(u);check(in!=null,"No se pudo abrir el archivo seleccionado.");return in;}
    static void spool(ContentResolver r,Uri u,File target,long limit) throws IOException {
        try(InputStream in=input(r,u);OutputStream out=new FileOutputStream(target)){copy(in,out,limit,null,null);}
    }
}
