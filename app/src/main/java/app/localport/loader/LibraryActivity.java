package app.localport.loader;

import android.app.*;
import android.content.*;
import android.graphics.*;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.os.*;
import android.view.*;
import android.widget.*;
import com.google.zxing.*;
import com.google.zxing.common.BitMatrix;
import java.io.*;
import java.util.*;
import static app.localport.loader.FilesIO.*;

public final class LibraryActivity extends Activity {
    private static final int FOLDER=1, ZIP=2, ENGINE=3, EXPORT=4, RESTORE=5;
    private static final int BG=0xff12191b, PANEL=0xff202a2c, TEXT=0xffecf1e9, MUTED=0xffb2c4bf, ACCENT=0xffa6db9b;
    private LocalStore store;private String selected,pickerId, autoId;private LinearLayout page,work;private ScrollView scroll;
    private long drawn=-1;private boolean wasBusy;private final Handler handler=new Handler(Looper.getMainLooper());
    private final Runnable tick=new Runnable(){public void run(){if(drawn!=WorkService.revision){drawn=WorkService.revision;
        try { if(wasBusy!=WorkService.busy){boolean done=wasBusy && !WorkService.busy;wasBusy=WorkService.busy;render();
            if(done && autoId!=null){String id=autoId;autoId=null;if(id.equals(selected)&&"Operación completada.".equals(WorkService.status)&&RuntimeFiles.ready(LibraryActivity.this))launch();}}
            else stateBox();
        }catch(Exception e){error(e);}}handler.postDelayed(this,400);}};
    @Override public void onCreate(Bundle b){super.onCreate(b);
        getWindow().setStatusBarColor(BG);getWindow().setNavigationBarColor(BG);
        try{
            store=new LocalStore(this);if(store.list().isEmpty())selected=store.create("Principal");else selected=getPreferences(0).getString("selected",null);
            if(selected==null || !new File(store.instance(selected),"name").isFile())selected=store.list().get(0).getName();
            if(b!=null){pickerId=b.getString("picker");autoId=b.getString("auto");}
            render();
        }catch(Exception e){error(e);}
    }
    @Override public void onSaveInstanceState(Bundle b){super.onSaveInstanceState(b);b.putString("picker",pickerId);b.putString("auto",autoId);}
    @Override public void onResume(){super.onResume();drawn=-1;handler.post(tick);}
    @Override public void onPause(){handler.removeCallbacks(tick);super.onPause();}
    private int dp(int n){return Math.round(getResources().getDisplayMetrics().density*n);}
    private GradientDrawable bg(int color,int radius){GradientDrawable g=new GradientDrawable();g.setCornerRadius(dp(radius));g.setColor(color);return g;}
    private TextView label(LinearLayout host,String text,int sp,int color,boolean bold){
        TextView v=new TextView(this);v.setText(text);v.setTextSize(sp);v.setTextColor(color);v.setPadding(0,dp(4),0,dp(5));if(bold)v.setTypeface(Typeface.DEFAULT,Typeface.BOLD);host.addView(v);return v;
    }
    private LinearLayout group(String title){
        LinearLayout box=new LinearLayout(this);box.setOrientation(LinearLayout.VERTICAL);box.setPadding(dp(16),dp(12),dp(16),dp(14));box.setBackground(bg(PANEL,14));
        LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(-1,-2);lp.topMargin=dp(13);page.addView(box,lp);
        label(box,title,19,TEXT,true);return box;
    }
    interface Action {void run()throws Exception;}
    private Button button(LinearLayout box,String name,boolean primary,Action fn){
        Button b=new Button(this);b.setAllCaps(false);b.setText(name);b.setTextColor(primary?BG:TEXT);
        b.setTypeface(Typeface.DEFAULT,Typeface.BOLD);b.setBackground(bg(primary?ACCENT:0xff344344,9));b.setMinHeight(dp(46));b.setEnabled(!WorkService.busy);
        LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(-1,-2);lp.topMargin=dp(6);box.addView(b,lp);
        b.setOnClickListener(v->{try{fn.run();}catch(Exception e){error(e);}});return b;
    }
    private void render()throws IOException{
        if(store==null || selected==null)return;
        if(!new File(store.instance(selected),"name").isFile()){
            List<File> remaining=store.list();selected=remaining.isEmpty()?store.create("Principal"):remaining.get(0).getName();
            getPreferences(0).edit().putString("selected",selected).apply();
        }
        int y=scroll==null?0:scroll.getScrollY();
        scroll=new ScrollView(this);scroll.setFillViewport(true);scroll.setBackgroundColor(BG);
        page=new LinearLayout(this);page.setOrientation(LinearLayout.VERTICAL);page.setPadding(dp(18),dp(22),dp(18),dp(26));scroll.addView(page);setContentView(scroll);
        if(Build.VERSION.SDK_INT>=35)scroll.setOnApplyWindowInsetsListener((v,in)->{android.graphics.Insets sys=in.getInsets(WindowInsets.Type.systemBars()|WindowInsets.Type.displayCutout());v.setPadding(sys.left,sys.top,sys.right,sys.bottom);return in;});
        label(page,"LocalPort",15,ACCENT,true);File inst=store.instance(selected);String name=read(new File(inst,"name"));
        label(page,name,32,TEXT,true);boolean installed=new File(inst,"current").isFile(),engine=RuntimeFiles.ready(this);
        label(page,installed?"Instalación local":"Selecciona los archivos de tu copia del juego para preparar esta instancia.",15,MUTED,false);
        work=new LinearLayout(this);work.setOrientation(LinearLayout.VERTICAL);page.addView(work);stateBox();
        if(installed && engine)button(page,"Abrir juego y controles",true,this::launch);
        LinearLayout g=group(installed?"Actualizar instalación":"Instalar juego");
        button(g,installed?"Actualizar desde carpeta":"Importar carpeta",!installed,()->pick(FOLDER));
        button(g,installed?"Actualizar desde ZIP":"Importar ZIP",false,()->pick(ZIP));
        button(g,installed?"Actualizar desde Steam":"Descargar con Steam Guard",false,()->start("steam",selected,null,null));
        if(installed)button(g,"Verificar integridad",false,()->start("verify",selected,null,null));
        g=group("Motor y controles");label(g,engine?"Motor local preparado.":"Selecciona en tu dispositivo el APK de rendimiento compatible que ya usas. Se importan el motor y tus controles.",14,MUTED,false);
        if(!engine){
            if(RuntimeFiles.installedDonor(this)!=null)button(g,"Usar motor ya instalado",true,()->start("installed-engine",selected,null,null));
            button(g,"Seleccionar APK del motor",false,()->pick(ENGINE));
        }
        g=group("Instancias");button(g,"Cambiar instancia",false,this::choose);button(g,"Crear instancia",false,()->nameDialog(false));button(g,"Cambiar nombre",false,()->nameDialog(true));
        button(g,"Eliminar instancia",false,()->new AlertDialog.Builder(this).setTitle("Eliminar "+name)
                .setMessage("Se borrarán los archivos instalados y las partidas de esta instancia. Puedes exportar una copia antes.")
                .setNegativeButton("Cancelar",null).setPositiveButton("Eliminar",(a,b)->start("delete",selected,null,null)).show());
        g=group("Partidas");button(g,"Exportar copia ZIP",false,()->pick(EXPORT));button(g,"Restaurar desde ZIP",false,()->
            new AlertDialog.Builder(this).setTitle("Restaurar partidas").setMessage("La copia reemplazará las partidas de "+name+" después de comprobar el ZIP.")
                .setNegativeButton("Cancelar",null).setPositiveButton("Elegir ZIP",(a,b)->pick(RESTORE)).show());
        scroll.post(()->scroll.scrollTo(0,y));
    }
    private void stateBox(){
        if(work==null)return;work.removeAllViews();String s=WorkService.status;if(s!=null && !s.isEmpty())label(work,s,15,ACCENT,false);
        if(WorkService.busy){
            String url=WorkService.qr;
            if(url!=null){try{
                BitMatrix grid=new MultiFormatWriter().encode(url,BarcodeFormat.QR_CODE,300,300);
                int[] pixels=new int[90000];for(int y=0;y<300;y++)for(int x=0;x<300;x++)pixels[y*300+x]=grid.get(x,y)?0xff000000:0xffffffff;
                Bitmap bitmap=Bitmap.createBitmap(pixels,300,300,Bitmap.Config.ARGB_8888);ImageView qr=new ImageView(this);qr.setImageBitmap(bitmap);qr.setContentDescription("QR para autorizar la cuenta en Steam Guard");
                LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(dp(192),dp(192));lp.gravity=Gravity.CENTER;work.addView(qr,lp);
                button(work,"Abrir en Steam Mobile",false,()->{
                    Intent open=new Intent(Intent.ACTION_VIEW,Uri.parse(url)).setPackage("com.valvesoftware.android.steam.community");
                    try{startActivity(open);}catch(ActivityNotFoundException e){throw fail("Escanea el QR con Steam Guard desde otro dispositivo.");}
                }).setEnabled(true);
            }catch(WriterException e){label(work,"No se pudo dibujar el QR.",14,MUTED,false);}}
            button(work,"Cancelar operación",false,()->startService(new Intent(this,WorkService.class).setAction("cancel"))).setEnabled(true);
        }
    }
    private void choose()throws IOException{
        List<File> fs=store.list();String[] names=new String[fs.size()];for(int i=0;i<fs.size();i++)names[i]=read(new File(fs.get(i),"name"));
        new AlertDialog.Builder(this).setTitle("Elegir instancia").setItems(names,(a,i)->select(fs.get(i).getName())).show();
    }
    private void select(String id){try{selected=id;getPreferences(0).edit().putString("selected",id).apply();render();}catch(IOException e){error(e);}}
    private void nameDialog(boolean rename)throws IOException{
        EditText field=new EditText(this);field.setSingleLine(true);field.setHint("Nombre de la instancia");if(rename)field.setText(read(new File(store.instance(selected),"name")));
        new AlertDialog.Builder(this).setTitle(rename?"Cambiar nombre":"Crear instancia").setView(field).setNegativeButton("Cancelar",null)
            .setPositiveButton("Guardar",(a,b)->{try{String name=field.getText().toString();if(rename){store.rename(store.instance(selected),name);render();}else select(store.create(name));}catch(IOException e){error(e);}}).show();
    }
    private void pick(int kind){
        pickerId=selected;Intent i;
        if(kind==FOLDER)i=new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE);
        else {i=new Intent(kind==EXPORT?Intent.ACTION_CREATE_DOCUMENT:Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE);
            i.setType(kind==EXPORT?"application/zip":"*/*");if(kind==EXPORT)i.putExtra(Intent.EXTRA_TITLE,"LocalPort-partidas.zip");if(kind==ZIP)i.putExtra(Intent.EXTRA_ALLOW_MULTIPLE,true);}
        i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);if(kind==EXPORT)i.addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION);startActivityForResult(i,kind);
    }
    @Override protected void onActivityResult(int request,int result,Intent data){super.onActivityResult(request,result,data);
        if(result!=RESULT_OK||data==null)return;String[] ops={"","folder","zip","engine","export","restore"};if(request<1||request>=ops.length)return;
        ArrayList<Uri> docs=new ArrayList<>();ClipData clip=data.getClipData();if(clip!=null)for(int i=0;i<clip.getItemCount();i++)docs.add(clip.getItemAt(i).getUri());
        Uri uri=data.getData();if(uri==null && !docs.isEmpty())uri=docs.get(0);if(uri!=null)start(ops[request],pickerId,uri,docs);
    }
    private void start(String op,String id,Uri uri,ArrayList<Uri> docs){
        if(WorkService.busy || id==null)return;Intent i=new Intent(this,WorkService.class).setAction(op).setData(uri).putExtra("id",id);
        if(uri!=null){ClipData clip=ClipData.newRawUri("archivo",uri);if(docs!=null)for(Uri u:docs)clip.addItem(new ClipData.Item(u));i.setClipData(clip);
            i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);if(op.equals("export"))i.addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION);}
        if(docs!=null)i.putParcelableArrayListExtra("documents",docs);
        try{if(Arrays.asList("zip","folder","steam").contains(op)&&!new File(store.instance(id),"current").exists())autoId=id;startForegroundService(i);}
        catch(Exception e){autoId=null;error(e);}
    }
    private void launch()throws IOException{
        try(LocalStore.Lease lock=store.lock()){store.prepareLaunch(store.instance(selected));}
        Intent i=new Intent().setClassName(this,"com.zerosievert.test.LauncherActivity");startActivity(i);
    }
    private void error(Exception e){
        String message=e instanceof IOException?e.getMessage():"No se pudo abrir esta opción.";
        AlertDialog.Builder d=new AlertDialog.Builder(this).setTitle("LocalPort").setMessage(message).setPositiveButton("Aceptar",null);
        if(message!=null && message.startsWith("Cierra el juego"))d.setNeutralButton("Cerrar juego",(a,b)->sendBroadcast(new Intent(getPackageName()+".EXIT_GAME").setPackage(getPackageName()),getPackageName()+".CONTROL"));
        d.show();
    }
}
