package app.localport.loader;

import android.app.*;
import android.content.Intent;
import android.content.pm.ApplicationInfo;
import dalvik.system.PathClassLoader;
import java.io.File;

public final class GameFactory extends AppComponentFactory {
    private static boolean game(){String process=Application.getProcessName();return process!=null && process.endsWith(":game");}
    @Override public ClassLoader instantiateClassLoader(ClassLoader original,ApplicationInfo app){
        if(!game())return original;
        File root=new File(app.dataDir,"no_backup/engine-v1");
        String dex=new File(root,"engine.jar")+File.pathSeparator+new File(root,"controls.jar")+File.pathSeparator+app.sourceDir;
        return new PathClassLoader(dex,app.nativeLibraryDir+File.pathSeparator+new File(root,"lib"),original.getParent());
    }
    @Override public Application instantiateApplication(ClassLoader loader,String name) throws InstantiationException,IllegalAccessException,ClassNotFoundException {
        return super.instantiateApplication(loader,game()?"app.localport.loader.HostApplication":name);
    }
}
