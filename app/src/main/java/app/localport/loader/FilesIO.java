package app.localport.loader;

import java.io.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.security.MessageDigest;
import java.text.Normalizer;
import java.util.Locale;
import java.util.UUID;
import java.util.zip.CRC32;

final class FilesIO {
    static final int BUFFER = 128 * 1024;
    static final long GIB = 1L << 30;
    static IOException fail(String message) { return new IOException(message); }
    static void check(boolean value, String message) throws IOException { if (!value) throw fail(message); }
    static void running() throws IOException { if (Thread.currentThread().isInterrupted()) throw fail("Operación cancelada."); }
    static String segment(String s) throws IOException {
        check(s != null && !s.isEmpty() && s.length() <= 240 && !s.equals(".") && !s.equals("..")
                && s.indexOf('/') < 0 && s.indexOf('\\') < 0 && s.indexOf(':') < 0
                && s.chars().noneMatch(c -> c < 32 || c == 127), "Nombre de archivo no válido.");
        return Normalizer.normalize(s, Normalizer.Form.NFC);
    }
    static String path(String s) throws IOException {
        check(s != null && s.length() <= 1024, "Ruta no válida.");
        String[] parts=s.split("/", -1);
        check(parts.length<=32, "Demasiados niveles de carpetas.");
        for (int i=0;i<parts.length;i++) parts[i]=segment(parts[i]);
        return String.join("/", parts);
    }
    static String fold(String s) { return s.toLowerCase(Locale.ROOT); }
    static String id() { return UUID.randomUUID().toString(); }
    static String uuid(String s) throws IOException {
        check(s!=null && s.matches("[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}"),"Identificador no válido.");
        return s;
    }
    static File directory(File f) throws IOException { check(f.isDirectory() || f.mkdirs(), "No se pudo crear la carpeta."); return f; }
    static MessageDigest sha() {
        try { return MessageDigest.getInstance("SHA-256"); }
        catch (Exception e) { throw new AssertionError(e); }
    }
    static String hex(byte[] data) {
        char[] out=new char[data.length*2]; String alphabet="0123456789abcdef";
        for(int i=0;i<data.length;i++){ int n=data[i]&255; out[i*2]=alphabet.charAt(n>>>4); out[i*2+1]=alphabet.charAt(n&15); }
        return new String(out);
    }
    static String nameHash(String name) { return hex(sha().digest(fold(name).getBytes(StandardCharsets.UTF_8))); }
    static final OutputStream SINK=new OutputStream() { public void write(int b) {} public void write(byte[] b,int o,int l) {} };
    static long copy(InputStream src, OutputStream dest,long limit, MessageDigest md, CRC32 crc) throws IOException {
        byte[] buf=new byte[BUFFER]; long count=0;
        for(int n;(n=src.read(buf))!=-1;) {
            running(); count+=n; check(count<=limit,"El archivo supera el tamaño permitido.");
            dest.write(buf,0,n); if(md!=null) md.update(buf,0,n); if(crc!=null) crc.update(buf,0,n);
        }
        return count;
    }
    static String digest(File f) throws IOException {
        try(InputStream in=new FileInputStream(f)){ MessageDigest md=sha(); copy(in,SINK,f.length(),md,null);return hex(md.digest()); }
    }
    static void remove(File f) { if (f==null)return;
        if(f.isDirectory() && !Files.isSymbolicLink(f.toPath())) { File[] a=f.listFiles(); if(a!=null) for(File item:a) remove(item); }
        f.delete();
    }
    static void cleanExcept(File parent,String keep) {
        File[] children=parent.listFiles();if(children!=null)for(File child:children)if(!child.getName().equals(keep))remove(child);
    }
    static void write(File f,String text) throws IOException {
        File t=File.createTempFile(".pointer-", ".tmp", directory(f.getParentFile()));
        try {
            try(FileOutputStream s=new FileOutputStream(t)) { s.write(text.getBytes(StandardCharsets.UTF_8)); s.getFD().sync(); }
            Files.move(t.toPath(),f.toPath(),StandardCopyOption.ATOMIC_MOVE,StandardCopyOption.REPLACE_EXISTING);
        } finally { t.delete(); }
    }
    static String read(File f) throws IOException { check(f.isFile() && f.length()<8192, "Falta información de la instancia."); return new String(Files.readAllBytes(f.toPath()),StandardCharsets.UTF_8); }
}
