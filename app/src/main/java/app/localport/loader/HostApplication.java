package app.localport.loader;

import android.app.*;
import android.content.*;
import android.content.res.*;
import android.content.res.loader.*;
import android.os.*;
import java.io.*;
import java.util.*;

/** Mounts the same asset set for Java, AAssetManager and the original renderer in the game process. */
public class HostApplication extends com.company.game.RunnerApplication implements Application.ActivityLifecycleCallbacks {
    public static String packageFile, saveDirectory;
    private static ResourcesLoader mounts;
    private static LocalStore.Lease lease;
    private File saveRoot;
    private final Set<Activity> open=Collections.newSetFromMap(new IdentityHashMap<>());
    private boolean closing;
    static void mount(Resources r){ if(mounts!=null)r.addLoaders(mounts); }
    private void provide(File apk)throws IOException{
        try(ParcelFileDescriptor fd=ParcelFileDescriptor.open(apk,ParcelFileDescriptor.MODE_READ_ONLY)){mounts.addProvider(ResourcesProvider.loadFromApk(fd));}
    }
    @Override public void onCreate(){
        try{
            LocalStore store=new LocalStore(this);lease=store.lock();
            File instance=store.instance(FilesIO.read(new File(store.control,"launch")));File v=store.version(instance);
            saveRoot=store.saves(instance);packageFile=new File(v,"content.pack").getPath();saveDirectory=saveRoot.getPath()+"/";
            mounts=new ResourcesLoader();provide(new File(RuntimeFiles.home(this),"resources.apk"));provide(new File(packageFile));
            mount(super.getResources());registerActivityLifecycleCallbacks(this);
            IntentFilter f=new IntentFilter(getPackageName()+".EXIT_GAME");BroadcastReceiver exit=new BroadcastReceiver(){
                @Override public void onReceive(Context c,Intent i){closing=true;for(Activity a:new ArrayList<>(open))a.finish();}
            };
            if(Build.VERSION.SDK_INT>=33)registerReceiver(exit,f,Context.RECEIVER_NOT_EXPORTED);
            else registerReceiver(exit,f,getPackageName()+".CONTROL",null);
        }catch(IOException e){throw new IllegalStateException("No se pudo abrir la instancia",e);}
        super.onCreate();
    }
    @Override public File getFilesDir(){return saveRoot!=null?saveRoot:super.getFilesDir();}
    @Override public void onActivityPreCreated(Activity a,Bundle state){
        mount(a.getResources());
        if(a.getClass().getName().equals("com.company.game.RunnerActivity"))a.setTheme(0x7f0d010e);
    }
    @Override public void onActivityCreated(Activity a,Bundle state){open.add(a);}
    @Override public void onActivityDestroyed(Activity a){open.remove(a);if(open.isEmpty() && !a.isChangingConfigurations())
        new Handler(Looper.getMainLooper()).postDelayed(()->{if(open.isEmpty()){android.os.Process.killProcess(android.os.Process.myPid());}},closing?50:800);}
    @Override public void onActivityStarted(Activity a){}
    @Override public void onActivityResumed(Activity a){}
    @Override public void onActivityPaused(Activity a){}
    @Override public void onActivityStopped(Activity a){}
    @Override public void onActivitySaveInstanceState(Activity a,Bundle state){}
}
