package com.company.game;

import android.content.Context;
import android.opengl.GLSurfaceView;
import android.util.AttributeSet;
import app.localport.loader.HostApplication;
import javax.microedition.khronos.egl.EGLConfig;
import javax.microedition.khronos.opengles.GL10;

public final class HostGLSurfaceView extends DemoGLSurfaceView {
    public HostGLSurfaceView(Context context,AttributeSet attrs){super(context,attrs);}
    @Override public void setRenderer(GLSurfaceView.Renderer engine){
        super.setRenderer(new GLSurfaceView.Renderer(){
            private void bind(){DemoRenderer.m_apkFilePath=HostApplication.packageFile;DemoRenderer.m_saveFilesDir=HostApplication.saveDirectory;}
            public void onSurfaceCreated(GL10 gl,EGLConfig cfg){engine.onSurfaceCreated(gl,cfg);bind();}
            public void onSurfaceChanged(GL10 gl,int w,int h){engine.onSurfaceChanged(gl,w,h);}
            public void onDrawFrame(GL10 gl){bind();engine.onDrawFrame(gl);}
        });
    }
}
