package app.localport.loader;

import java.io.*;
import java.util.Arrays;
import static app.localport.loader.FilesIO.*;

/** Pinned RFC 3284 profile: default code table, source windows, ADD and COPY/SELF. */
public final class Delta {
    private static final int WINDOW = 4 << 20;
    static int number(InputStream s) throws IOException {
        int value=0;
        for(int i=0;i<5;i++){int b=s.read();check(b>=0 && value<=Integer.MAX_VALUE>>>7,"Número VCDIFF no válido.");
            value=(value<<7)|(b&127); if((b&128)==0) return value; }
        throw fail("Número VCDIFF demasiado largo.");
    }
    static byte[] bytes(InputStream in,int count,int limit) throws IOException {
        check(count>=0 && count<=limit,"Sección VCDIFF no válida."); byte[] a=new byte[count]; new DataInputStream(in).readFully(a);return a;
    }
    public static void apply(File source, InputStream patch, File target,long expected) throws IOException {
        check(Arrays.equals(bytes(patch,5,5),new byte[]{(byte)0xd6,(byte)0xc3,(byte)0xc4,0,0}),"Cabecera VCDIFF desconocida.");
        byte[] buffer=new byte[BUFFER]; long total=0;
        try(RandomAccessFile base=new RandomAccessFile(source,"r"); OutputStream out=new BufferedOutputStream(new FileOutputStream(target),BUFFER)){
            for(int flag;(flag=patch.read())!=-1;) {
                running(); check(flag==1,"Modo VCDIFF no admitido.");
                int size=number(patch), offset=number(patch), dataLength=number(patch);
                check(size<=WINDOW && (long)offset+size<=base.length(),"Ventana fuera del original.");
                ByteArrayInputStream body=new ByteArrayInputStream(bytes(patch,dataLength,WINDOW+4096));
                int result=number(body);check(result>0 && result<=WINDOW && total+result<=expected && body.read()==0,"Ventana de salida no válida.");
                int adds=number(body),ops=number(body),addresses=number(body);
                ByteArrayInputStream literal=new ByteArrayInputStream(bytes(body,adds,WINDOW));
                ByteArrayInputStream instructions=new ByteArrayInputStream(bytes(body,ops,WINDOW));
                ByteArrayInputStream refs=new ByteArrayInputStream(bytes(body,addresses,WINDOW));
                int done=0;
                while(instructions.available()>0){
                    int op=instructions.read(),n=number(instructions);check(n>0 && n<=result-done,"Longitud VCDIFF incorrecta.");
                    if(op==1){check(literal.available()>=n,"Faltan literales.");out.write(bytes(literal,n,WINDOW));}
                    else if(op==19){int at=number(refs);check((long)at+n<=size,"Copia fuera de la ventana.");base.seek((long)offset+at);
                        for(int left=n;left>0;) {int step=Math.min(buffer.length,left);base.readFully(buffer,0,step);out.write(buffer,0,step);left-=step;}}
                    else throw fail("Instrucción VCDIFF no admitida.");
                    done+=n;
                }
                check(done==result && literal.available()+refs.available()+body.available()==0,"Ventana VCDIFF incompleta.");total+=done;
            }
            check(total==expected,"Salida VCDIFF truncada.");
        }
    }
}
