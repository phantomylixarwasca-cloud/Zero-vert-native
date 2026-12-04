package app.localport.loader;

import java.io.*;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.*;
import java.util.zip.*;
import static app.localport.loader.FilesIO.*;

final class Content {
    static final String ORIGINAL="95252ac09897e99ca7f10e40e99d25f5c099e67fa912c0f7cabce73f9a7a7daa";
    static final String TARGET="174bf7d6a0b51b50ba3042824c186f8cffc29d6c20feb112f0e2691f7ccc5840";
    static final long LENGTH=375855256;
    interface Status { void show(String text); }
    static class Item { final long size; final String sha; Item(long size,String sha){this.size=size;this.sha=sha;} }
    final Map<String,Item> catalog=new HashMap<>();
    Content(InputStream stream) throws IOException {
        check(stream!=null,"Catálogo de compatibilidad ausente.");
        try(BufferedReader r=new BufferedReader(new InputStreamReader(stream,StandardCharsets.UTF_8))){
            String line;while((line=r.readLine())!=null){ String[] c=line.split("\t");check(c.length==3 && c[0].length()==64 && c[2].length()==64,"Catálogo no válido.");
                check(catalog.put(c[0],new Item(Long.parseLong(c[1]),c[2]))==null,"Registro duplicado.");}
        }
    }
    private long verified(Source.Open file, OutputStream out, Item spec, String label) throws IOException {
        CRC32 crc=new CRC32();MessageDigest md=sha();long count;
        try(InputStream in=file.open()){count=copy(in,out,spec.size,md,crc);}
        String got=hex(md.digest());check(count==spec.size && got.equals(spec.sha),
                label+" incompatible o dañado. SHA-256 leído: "+got);
        return crc.getValue();
    }
    private static void stored(ZipOutputStream zip,String name,File f,long crc) throws IOException {
        ZipEntry z=new ZipEntry("assets/"+name);z.setMethod(ZipEntry.STORED);z.setSize(f.length());z.setCompressedSize(f.length());z.setCrc(crc);zip.putNextEntry(z);
        try(InputStream in=new FileInputStream(f)){copy(in,zip,f.length(),null,null);} zip.closeEntry();
    }
    void install(Source src, File stage, InputStream patch, Status progress) throws IOException {
        String data=null;
        for(String p:src.files.keySet()) if(fold(p).equals("data.win") || fold(p).endsWith("/data.win")){
            check(data==null,"Hay varios data.win. Selecciona una sola instalación.");data=p;}
        check(data!=null,"Falta data.win. Selecciona la carpeta completa de tu copia de PC.");
        String root=data.substring(0,data.lastIndexOf('/')+1);
        Map<String,Source.Open> matched=new TreeMap<>();
        for(Map.Entry<String,Source.Open> e:src.files.entrySet()) if(e.getKey().startsWith(root)){
            String p=fold(e.getKey().substring(root.length()));if(catalog.containsKey(nameHash(p)))matched.put(p,e.getValue());}
        check(matched.size()==catalog.size(),"Faltan "+(catalog.size()-matched.size())+" recursos compatibles. Importa la carpeta completa.");
        long size=LENGTH;for(Item s:catalog.values())size+=s.size;
        check(stage.getUsableSpace()>=size*2+30_000_000,"Espacio insuficiente. Se necesitan "+((size*2+30_000_000+999999)/1000000)+" MB libres para esta instalación.");
        File assets=directory(new File(stage,"assets")),raw=new File(stage,"original.tmp"), game=new File(assets,"game.droid");
        progress.show("Verificando data.win…");
        try(OutputStream out=new FileOutputStream(raw)){verified(src.files.get(data),out,new Item(LENGTH,ORIGINAL),"data.win");}
        progress.show("Aplicando el parche de gráficos…");Delta.apply(raw,patch,game,LENGTH);check(raw.delete(),"No se pudo liberar el temporal.");
        CRC32 crc=new CRC32(); MessageDigest md=sha();
        try(InputStream in=new FileInputStream(game)){copy(in,SINK,LENGTH,md,crc);}
        check(hex(md.digest()).equals(TARGET),"La salida del parche no coincide.");
        int count=0;
        try(ZipOutputStream pack=new ZipOutputStream(new BufferedOutputStream(new FileOutputStream(new File(stage,"content.pack")),BUFFER))){
            stored(pack,"game.droid",game,crc.getValue());
            for(Map.Entry<String,Source.Open> e:matched.entrySet()){
                String p=e.getKey();File f=new File(assets,p);directory(f.getParentFile());long checksum;
                if(++count%16==0)progress.show("Verificando recursos · "+count+"/"+matched.size());
                try(OutputStream out=new FileOutputStream(f)){checksum=verified(e.getValue(),out,catalog.get(nameHash(p)),p);}
                if(p.equals(MobileProfiles.MENU))checksum=MobileProfiles.apply(f);
                stored(pack,p,f,checksum);
            }
        }
    }
    void verify(File version,Status status) throws IOException {
        File assets=new File(version,"assets");try(Source loose=Source.disk(assets);Source packed=Source.zip(new File(version,"content.pack"))){
            check(loose.files.size()==catalog.size()+1 && packed.files.size()==loose.files.size(),"La instalación está incompleta.");
            int i=0;
            for(Map.Entry<String,Source.Open> e:loose.files.entrySet()){
                String p=e.getKey(); Item spec=p.equals("game.droid")?new Item(LENGTH,TARGET):catalog.get(nameHash(p));
                if(p.equals(MobileProfiles.MENU))spec=MobileProfiles.INSTALLED;
                Source.Open entry=packed.files.get("assets/"+p);check(spec!=null && entry!=null,"Recurso inesperado o ausente.");
                if(i++%24==0)status.show("Comprobando instalación · "+i+"/"+loose.files.size());
                verified(e.getValue(),SINK,spec,p);verified(entry,SINK,spec,p);
            }
        }
    }
}
