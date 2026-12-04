package app.localport.loader;

import java.io.*;
import java.util.*;
import java.util.zip.*;
import static app.localport.loader.FilesIO.*;

final class SaveArchive {
    static final long LIMIT=512L<<20;
    static final String SIGNATURE="localport-save-v1";
    static void export(File dir,OutputStream dest) throws IOException {
        try(Source s=Source.disk(dir);ZipOutputStream zip=new ZipOutputStream(new BufferedOutputStream(dest))){
            check(!s.files.isEmpty(),"Aún no hay partidas en esta instancia.");
            zip.putNextEntry(new ZipEntry(SIGNATURE));zip.write(1);zip.closeEntry();long total=0;
            for(Map.Entry<String,Source.Open> entry:s.files.entrySet()) {
                zip.putNextEntry(new ZipEntry("saves/"+entry.getKey()));
                try(InputStream in=entry.getValue().open()){total+=copy(in,zip,LIMIT-total,null,null);}zip.closeEntry();
            }
        }
    }
    static void restore(File inst, File archive) throws IOException {
        File parent=directory(new File(inst,"saves"));File pointer=new File(inst,"save-current");
        cleanExcept(parent,read(pointer));String id=id();File stage=directory(new File(parent,id));boolean ok=false;
        try(Source s=Source.zip(archive)){
            boolean own=s.files.containsKey(SIGNATURE);if(own)try(InputStream mark=s.files.get(SIGNATURE).open()){check(mark.read()==1 && mark.read()==-1,"Formato de copia desconocido.");}
            int count=0;long total=0;
            for(Map.Entry<String,Source.Open> entry:s.files.entrySet()) {
                String p=entry.getKey();if(own && p.equals(SIGNATURE))continue;
                if(own){check(p.startsWith("saves/"),"Copia de partidas no válida.");p=path(p.substring(6));}
                else check(fold(p).matches(".+\\.(sav|save|dat|ini|json|txt|bak)"),"El ZIP debe contener únicamente partidas o una copia exportada.");
                check(++count<=4096,"Demasiados archivos de partida.");
                File f=new File(stage,p);directory(f.getParentFile());
                CRC32 crc=new CRC32();ZipEntry meta=s.zipMetadata.get(entry.getKey());long byteCount;
                try(InputStream in=entry.getValue().open();OutputStream out=new FileOutputStream(f)){byteCount=copy(in,out,LIMIT-total,null,crc);}
                check(meta!=null && byteCount==meta.getSize() && crc.getValue()==meta.getCrc(),"La copia ZIP contiene una partida dañada.");
                total+=byteCount;
            }
            check(count>0 && total>0,"La copia está vacía.");write(pointer,id);ok=true;cleanExcept(parent,id);
        }finally{if(!ok)remove(stage);}
    }
}
