package app.localport.loader;

import java.io.*;
import java.nio.file.Files;
import java.util.*;
import java.util.zip.ZipFile;
import java.util.zip.ZipEntry;
import static app.localport.loader.FilesIO.*;

class Source implements AutoCloseable {
    interface Open { InputStream open() throws IOException; }
    final Map<String,Open> files=new LinkedHashMap<>();
    final Set<String> seen=new HashSet<>();
    private ZipFile zip;
    final Map<String,ZipEntry> zipMetadata=new HashMap<>();
    void put(String name, Open open) throws IOException {
        name=path(name); check(seen.size()<40000 && seen.add(fold(name)), "Archivo repetido o demasiados archivos.");
        if(open!=null) files.put(name,open);
    }
    static Source zip(File f) throws IOException {
        Source s=new Source(); s.zip=new ZipFile(f);
        try { Enumeration<? extends ZipEntry> entries=s.zip.entries();
            while(entries.hasMoreElements()) { running(); ZipEntry e=entries.nextElement();String n=e.getName();
                if(e.isDirectory())s.put(n.substring(0,n.length()-1),null); else {s.put(n,()->s.zip.getInputStream(e));s.zipMetadata.put(path(n),e);} }
            return s;
        } catch(Throwable e){s.close();throw e;}
    }
    static Source disk(File root) throws IOException { Source s=new Source(); s.diskTree(root,""); return s; }
    private void diskTree(File d,String prefix) throws IOException {
        File[] fs=d.listFiles(); check(fs!=null,"No se pudo leer la carpeta.");
        for(File f:fs){running();String p=prefix+segment(f.getName());check(!Files.isSymbolicLink(f.toPath()),"Enlace simbólico no admitido.");
            if(f.isDirectory()){put(p,null);diskTree(f,p+"/");}else if(f.isFile()) put(p,()->new FileInputStream(f));}
    }
    public void close() throws IOException { if(zip!=null)zip.close(); }
}
