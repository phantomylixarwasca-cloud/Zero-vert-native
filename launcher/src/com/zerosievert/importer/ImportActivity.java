package com.zerosievert.importer;
import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.graphics.Color;
import android.view.Gravity;
import android.widget.*;
import java.io.*;
import java.util.*;
import java.util.zip.*;
public final class ImportActivity extends Activity {
    private static final int PICK=101;
    private static final long LIMIT=8L*1024*1024*1024;
    private Button button;
    private TextView status;
    private boolean busy;
    private File target(){return new File(getFilesDir(),"game.zip");}
    @Override public void onCreate(Bundle state){
        super.onCreate(state);
        LinearLayout layout=new LinearLayout(this);
        layout.setOrientation(LinearLayout.VERTICAL);
        layout.setGravity(Gravity.CENTER);
        layout.setPadding(32,32,32,32);
        layout.setBackgroundColor(Color.rgb(17,22,25));
        TextView title=new TextView(this);
        title.setText("ZERO SIEVERT");
        title.setTextColor(Color.WHITE);title.setTextSize(29);title.setGravity(Gravity.CENTER);
        layout.addView(title);
        status=new TextView(this);status.setTextSize(16);status.setTextColor(Color.LTGRAY);status.setGravity(Gravity.CENTER);
        status.setPadding(0,24,0,24);layout.addView(status);
        button=new Button(this);button.setAllCaps(false);button.setText("Importar ZIP");button.setOnClickListener(v->pick());layout.addView(button);
        setContentView(layout);
        status.setText(target().isFile()?"ZIP guardado. Motor de juego pendiente.":"Selecciona el ZIP de tu juego.");
        if(state==null&&!target().isFile())button.post(()->pick());
    }
    private void pick(){
        if(busy)return;
        Intent i=new Intent(Intent.ACTION_OPEN_DOCUMENT);
        i.addCategory(Intent.CATEGORY_OPENABLE);i.setType("*/*");
        startActivityForResult(i,PICK);
    }
    @Override protected void onActivityResult(int request,int result,Intent data){
        super.onActivityResult(request,result,data);
        if(request!=PICK||result!=RESULT_OK||data==null||data.getData()==null||busy)return;
        Uri uri=data.getData();busy=true;button.setEnabled(false);status.setText("Verificando ZIP…");
        new Thread(()->{
            String message;
            File tmp=null;
            try{
                tmp=File.createTempFile("import-",".tmp",getFilesDir());
                try(InputStream in=getContentResolver().openInputStream(uri);OutputStream out=new FileOutputStream(tmp)){
                    if(in==null)throw new IOException("No se puede abrir el archivo.");
                    byte[] buf=new byte[65536];long total=0;int n;
                    while((n=in.read(buf))!=-1){total+=n;if(total>LIMIT)throw new IOException("ZIP demasiado grande.");out.write(buf,0,n);}
                }
                boolean found=false;long total=0;int count=0;Set<String> names=new HashSet<>();
                try(ZipFile z=new ZipFile(tmp)){
                    Enumeration<? extends ZipEntry> entries=z.entries();
                    while(entries.hasMoreElements()){
                        ZipEntry e=entries.nextElement();String name=e.getName();
                        if(++count>50000||name.isEmpty()||name.startsWith("/")||name.indexOf((char)92)>=0||name.indexOf(':')>=0||Arrays.asList(name.split("/")).contains("..")||!names.add(name))throw new IOException("ZIP no válido.");
                        if(e.isDirectory())continue;
                        long size=e.getSize();if(size<0||size>LIMIT-total)throw new IOException("ZIP demasiado grande.");total+=size;
                        if(name.equals("data.win")||name.endsWith("/data.win"))found=true;
                    }
                }
                if(!found)throw new IOException("El ZIP no contiene data.win.");
                android.system.Os.rename(tmp.getAbsolutePath(),target().getAbsolutePath());
                message="ZIP importado correctamente. Motor de juego pendiente.";
            }catch(Exception e){message="No se pudo importar: "+e.getMessage();}
            finally{if(tmp!=null)tmp.delete();}
            final String text=message;
            runOnUiThread(()->{busy=false;button.setEnabled(true);status.setText(text);});
        },"zip-import").start();
    }
}
