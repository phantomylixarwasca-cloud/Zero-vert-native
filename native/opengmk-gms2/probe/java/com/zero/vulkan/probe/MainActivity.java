package com.zero.vulkan.probe;
import android.app.Activity;
import android.os.Bundle;
import android.content.Intent;
import android.net.Uri;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.widget.*;
import android.view.ViewGroup;
import android.view.SurfaceView;
import android.view.SurfaceHolder;
import android.view.Surface;
import java.io.*;
import java.util.zip.*;
public class MainActivity extends Activity {
    private static boolean gpuLoaded=false,aotLoaded=false;
    private static synchronized void loadGpu(){if(!gpuLoaded){System.loadLibrary("zero_vulkan_probe");gpuLoaded=true;}}
    private static synchronized void loadAot(){if(!aotLoaded){System.loadLibrary("zero_aot_probe");aotLoaded=true;}}
    private String startupError(Throwable e){return android.util.Log.getStackTraceString(e);}

    private static native int[] nativeRender(String path);
    private static native int[] nativeRoom(String path);
    private static native String nativeReport();
    private static native String nativePresent(String path,Surface surface,int width,int height);
    private static native String nativeAot(String path);
    private TextView status;
    private ImageView image;
    private Button pick,run,present,aot,room;
    private SurfaceView surfaceView;
    private static final long LIMIT=1500L*1024*1024;
    private File data;
    @Override public void onCreate(Bundle state){
        super.onCreate(state);
        data=new File(getFilesDir(),"data.win");
        ScrollView scroll=new ScrollView(this);
        LinearLayout layout=new LinearLayout(this);layout.setOrientation(LinearLayout.VERTICAL);layout.setPadding(24,24,24,24);
        layout.setBackgroundColor(Color.rgb(21,25,32));scroll.addView(layout);
        TextView title=new TextView(this);title.setText("ZERO Sievert Native 0.5.9 — terrain + sprites preview");title.setTextColor(Color.WHITE);title.setTextSize(24);layout.addView(title);
        status=new TextView(this);status.setTextColor(Color.WHITE);status.setTextSize(16);status.setTextIsSelectable(true);
        status.setText("Import your own data.win, game.droid or reference APK. This is a GPU diagnostic, not a playable port.");
        layout.addView(status);
        pick=new Button(this);pick.setText("Import local game data");layout.addView(pick);
        run=new Button(this);run.setText("Run physical Vulkan test");layout.addView(run);run.setEnabled(data.isFile());
        image=new ImageView(this);image.setAdjustViewBounds(true);image.setScaleType(ImageView.ScaleType.FIT_CENTER);layout.addView(image,new LinearLayout.LayoutParams(-1,-2));
        surfaceView=new SurfaceView(this);
        surfaceView.setVisibility(android.view.View.GONE);
        layout.addView(surfaceView,new LinearLayout.LayoutParams(-1,(int)(300*getResources().getDisplayMetrics().density)));
        room=new Button(this);room.setText("Render original room preview");layout.addView(room);room.setEnabled(data.isFile());room.setOnClickListener(v->testRoom());
        present=new Button(this);present.setText("Present original room via Vulkan");layout.addView(present);present.setEnabled(data.isFile());
        present.setOnClickListener(v->testSurface());
        aot=new Button(this);aot.setText("Run local ARM64 code test");layout.addView(aot);aot.setEnabled(data.isFile());
        aot.setOnClickListener(v->testAot());
        Button copy=new Button(this);copy.setText("Copy diagnostic report");layout.addView(copy);
        copy.setOnClickListener(v->{android.content.ClipboardManager cm=(android.content.ClipboardManager)getSystemService(CLIPBOARD_SERVICE);cm.setPrimaryClip(android.content.ClipData.newPlainText("ZERO Vulkan",status.getText()));});
        pick.setOnClickListener(v->{Intent i=new Intent(Intent.ACTION_OPEN_DOCUMENT);i.setType("*/*");i.addCategory(Intent.CATEGORY_OPENABLE);startActivityForResult(i,7);});
        run.setOnClickListener(v->test());setContentView(scroll);
        status.setText("Startup OK — Java UI ready. Native libraries load only on demand. "+(data.isFile()?"Local data ready.":"Import your local game data."));
        Button check=new Button(this);check.setText("Check native libraries");layout.addView(check);
        check.setOnClickListener(v->{
            busy(true);new Thread(()->{
                String g,a;
                try{loadGpu();g="GPU library: loaded";}catch(Throwable e){g="GPU library: "+startupError(e);}
                try{loadAot();a="ARM64 library: loaded";}catch(Throwable e){a="ARM64 library: "+startupError(e);}
                final String report=g+"\n"+a;
                runOnUiThread(()->{status.setText(report);busy(false);});
            }).start();
        });
    }
    private void busy(boolean b){pick.setEnabled(!b);run.setEnabled(!b&&data.isFile());present.setEnabled(!b&&data.isFile());aot.setEnabled(!b&&data.isFile());room.setEnabled(!b&&data.isFile());}
    private static void transfer(InputStream in,File file)throws IOException{
        try(OutputStream out=new BufferedOutputStream(new FileOutputStream(file))){
            byte[] buf=new byte[1024*1024];long total=0;int n;
            while((n=in.read(buf))!=-1){total+=n;if(total>LIMIT)throw new IOException("Import exceeds 1500 MiB limit");out.write(buf,0,n);}
        }
    }
    @Override protected void onActivityResult(int req,int result,Intent intent){
        super.onActivityResult(req,result,intent);
        if(req!=7||result!=RESULT_OK||intent==null||intent.getData()==null)return;
        Uri uri=intent.getData();busy(true);status.setText("Importing local file...");
        new Thread(()->{
            File temp=new File(getFilesDir(),"import.tmp"),candidate=new File(getFilesDir(),"data.tmp");
            try{
                try(InputStream in=getContentResolver().openInputStream(uri)){if(in==null)throw new IOException("Cannot open file");transfer(in,temp);}
                byte[] magic=new byte[4];try(DataInputStream in=new DataInputStream(new FileInputStream(temp))){in.readFully(magic);}
                if(magic[0]=='P'&&magic[1]=='K'){
                    try(ZipFile z=new ZipFile(temp)){
                        ZipEntry entry=z.getEntry("assets/game.droid");if(entry==null)entry=z.getEntry("data.win");
                        if(entry==null)throw new IOException("No assets/game.droid or data.win inside archive");
                        try(InputStream in=z.getInputStream(entry)){transfer(in,candidate);}
                    }
                }else{if(!temp.renameTo(candidate))throw new IOException("Cannot move imported file");}
                try(DataInputStream in=new DataInputStream(new FileInputStream(candidate))){in.readFully(magic);}
                if(magic[0]!='F'||magic[1]!='O'||magic[2]!='R'||magic[3]!='M')throw new IOException("Not a GameMaker FORM file");
                android.system.Os.rename(candidate.getAbsolutePath(),data.getAbsolutePath());
                runOnUiThread(()->{status.setText("Local data imported. Ready for Vulkan GPU test.");busy(false);});
            }catch(Throwable e){runOnUiThread(()->{status.setText("Import failed: "+e);busy(false);});}
            finally{temp.delete();candidate.delete();}
        }).start();
    }
    private void testAot(){
        busy(true);status.setText("Compiling isolated routines, getters and assignments to native ARM64...");
        new Thread(()->{
            try{loadAot();String report=nativeAot(data.getAbsolutePath());runOnUiThread(()->{status.setText(report);busy(false);});}
            catch(Throwable e){runOnUiThread(()->{status.setText("ARM64 test failed: "+startupError(e));busy(false);});}
        }).start();
    }
    private void testSurface(){
        if(surfaceView.getVisibility()!=android.view.View.VISIBLE){
            surfaceView.setVisibility(android.view.View.VISIBLE);
            status.setText("Surface enabled. Tap direct Vulkan surface test again when visible.");return;
        }
        SurfaceHolder holder=surfaceView.getHolder();
        Surface surface=holder.getSurface();
        int width=holder.getSurfaceFrame().width(),height=holder.getSurfaceFrame().height();
        if(!surface.isValid()||width<=0||height<=0){status.setText("Surface not ready; keep preview visible and retry.");return;}
        busy(true);status.setText("Rendering 120 static-scene frames to Android Vulkan surface...");
        new Thread(()->{
            try{
                loadGpu();String report=nativePresent(data.getAbsolutePath(),surface,width,height);
                runOnUiThread(()->{status.setText(report);busy(false);});
            }catch(Throwable e){runOnUiThread(()->{status.setText("Surface test failed: "+startupError(e));busy(false);});}
        }).start();
    }
    private void testRoom(){
        busy(true);status.setText("Rendering original static room viewport...");
        new Thread(()->{
            try{
                loadGpu();int[] pixels=nativeRoom(data.getAbsolutePath());String report=nativeReport();
                Bitmap bitmap=Bitmap.createBitmap(pixels,512,512,Bitmap.Config.ARGB_8888);
                runOnUiThread(()->{image.setImageBitmap(bitmap);status.setText(report);busy(false);});
            }catch(Throwable e){runOnUiThread(()->{status.setText("Room preview failed: "+startupError(e));busy(false);});}
        }).start();
    }
    private void test(){
        busy(true);status.setText("Running Vulkan offscreen render and exact pixel comparison...");
        new Thread(()->{
            try{
                loadGpu();int[] pixels=nativeRender(data.getAbsolutePath());String report=nativeReport();
                Bitmap bitmap=Bitmap.createBitmap(pixels,512,512,Bitmap.Config.ARGB_8888);
                runOnUiThread(()->{image.setImageBitmap(bitmap);status.setText(report);busy(false);});
            }catch(Throwable e){runOnUiThread(()->{status.setText("Vulkan test failed: "+startupError(e));busy(false);});}
        }).start();
    }
}
