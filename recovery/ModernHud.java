package com.zerosievert.test;

import android.app.*;
import android.content.*;
import android.content.pm.ActivityInfo;
import android.content.res.ColorStateList;
import android.graphics.*;
import android.graphics.drawable.GradientDrawable;
import android.os.*;
import android.view.*;
import android.widget.*;
import org.json.*;
import java.util.*;
import java.io.*;
import java.util.regex.*;
import android.net.Uri;
import android.hardware.input.InputManager;
import android.opengl.GLSurfaceView;
import java.lang.ref.WeakReference;

/** Android UI adaptation of Reloaded's profile / placement / preview approach.
 * Existing game, gamepad bridge and asset loading remain unchanged. */
public final class ModernHud {
    private static final int BG=0xff101510, PANEL=0xff263129, ACCENT=0xffd6ba65, TEXT=0xffe9eadf, MUTED=0xffaeb9aa;
    private static final String PREF="zero_modern_hud";
    private static boolean menuMode;
    private static ControlLayout menuLayout;
    private static float globalOpacity=1;
    private static int viewportW=1536,viewportH=716;
    private static volatile String latestPerformanceMetrics="Sin muestra CPU",latestGameFps="No disponible";
    private static final Handler handler=new Handler(Looper.getMainLooper());
    // Optional native keyboard/mouse input, separate from the Xbox-style gamepad.
    private static WeakReference<View> desktopOverlay=new WeakReference<>(null);
    private static final Set<Integer> desktopKeys=new HashSet<>();
    private static int desktopButtons=0;
    private static Window mouseWindow;
    private static Window.Callback originalMouseCallback, mouseCallback;
    private static float relativeX,relativeY;
    private static boolean relativeInitialized=false;
    private static MouseCursor mouseCursor;
    private static boolean relativeMouse(Context c){return Build.VERSION.SDK_INT>=26&&prefs(c).getBoolean("mouse_relative",false);}
    private static float mouseGain(Context c){return clamp(prefs(c).getInt("mouse_sensitivity",100),25,300)/100f;}
    private static void installMouseDispatch(View v){
        if(!(v.getContext() instanceof Activity))return;
        Window win=((Activity)v.getContext()).getWindow();
        Window.Callback original=win.getCallback();
        if(original==null)return;
        Window.Callback wrapper=(Window.Callback)java.lang.reflect.Proxy.newProxyInstance(
            Window.Callback.class.getClassLoader(),new Class<?>[]{Window.Callback.class},(proxy,method,args)->{
                String name=method.getName();
                if("dispatchKeyEvent".equals(name)&&args!=null&&args.length==1&&args[0] instanceof KeyEvent){
                    KeyEvent event=(KeyEvent)args[0];
                    HudWatch watch=hudWatches.get(v);if(watch!=null)watch.keyInput(event);
                    if(desktopKey(event))return true;
                }
                if(("dispatchGenericMotionEvent".equals(name)||"dispatchTouchEvent".equals(name))&&args!=null&&args.length==1&&args[0] instanceof MotionEvent){
                    MotionEvent event=(MotionEvent)args[0];
                    HudWatch watch=hudWatches.get(v);if(watch!=null)watch.motionInput(event);
                    if(desktopMouse(event))return true;
                }
                try{return method.invoke(original,args);}
                catch(java.lang.reflect.InvocationTargetException e){throw e.getCause();}
            });
        originalMouseCallback=original;mouseCallback=wrapper;mouseWindow=win;win.setCallback(wrapper);
        if(Build.VERSION.SDK_INT>=26)v.setOnCapturedPointerListener((view,event)->desktopMouse(event));
    }
    private static void removeMouseDispatch(View v){
        if(Build.VERSION.SDK_INT>=26){
            if(v.hasPointerCapture())v.releasePointerCapture();
            v.setOnCapturedPointerListener(null);
        }
        if(mouseWindow!=null&&mouseWindow.getCallback()==mouseCallback)mouseWindow.setCallback(originalMouseCallback);
        mouseWindow=null;originalMouseCallback=null;mouseCallback=null;
        if(mouseCursor!=null&&mouseCursor.getParent() instanceof ViewGroup)((ViewGroup)mouseCursor.getParent()).removeView(mouseCursor);
        mouseCursor=null;relativeInitialized=false;
    }
    private static final class MouseCursor extends View{
        final Paint paint=new Paint(Paint.ANTI_ALIAS_FLAG);
        float x,y;
        MouseCursor(Context c){super(c);setClickable(false);setFocusable(false);setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);}
        protected void onDraw(Canvas canvas){
            super.onDraw(canvas);float r=dp(getContext(),7);
            paint.setStyle(Paint.Style.STROKE);paint.setStrokeWidth(dp(getContext(),3));paint.setColor(0xff111111);
            canvas.drawCircle(x,y,r,paint);
            paint.setStrokeWidth(dp(getContext(),1));paint.setColor(0xffe9f3e1);canvas.drawCircle(x,y,r,paint);
            paint.setStyle(Paint.Style.FILL);canvas.drawCircle(x,y,dp(getContext(),1.5f),paint);
        }
    }
    private static void showRelativeCursor(View v,float x,float y){
        if(!(v.getParent() instanceof FrameLayout))return;
        FrameLayout parent=(FrameLayout)v.getParent();
        if(mouseCursor==null){
            mouseCursor=new MouseCursor(v.getContext());
            parent.addView(mouseCursor,new FrameLayout.LayoutParams(-1,-1));
        }
        mouseCursor.x=x+v.getLeft();mouseCursor.y=y+v.getTop();
        mouseCursor.setVisibility(View.VISIBLE);mouseCursor.invalidate();
    }
    private static void hideRelativeCursor(){
        if(mouseCursor!=null)mouseCursor.setVisibility(View.GONE);
    }
    private static boolean desktopEnabled(Context c){return prefs(c).getBoolean("desktop_input",true);}
    public static boolean desktopKey(KeyEvent e){
        View v=desktopOverlay.get();InputDevice d=e.getDevice();
        if(v==null||!desktopEnabled(v.getContext())||d==null||d.isVirtual()||!e.isFromSource(InputDevice.SOURCE_KEYBOARD))return false;
        if(d.getKeyboardType()!=InputDevice.KEYBOARD_TYPE_ALPHABETIC)return false;
        int key=e.getKeyCode();
        if(KeyEvent.isGamepadButton(key)||key==KeyEvent.KEYCODE_BACK||key==KeyEvent.KEYCODE_HOME||key==KeyEvent.KEYCODE_POWER||key==KeyEvent.KEYCODE_VOLUME_UP||key==KeyEvent.KEYCODE_VOLUME_DOWN||key==KeyEvent.KEYCODE_VOLUME_MUTE)return false;
        if(Build.VERSION.SDK_INT>=26&&key==KeyEvent.KEYCODE_ESCAPE&&v.hasPointerCapture()){
            if(e.getAction()==KeyEvent.ACTION_DOWN){v.releasePointerCapture();releaseDesktopMouse();hideRelativeCursor();relativeInitialized=false;}
            return true;
        }
        if(!NativeInput.ready())return false;
        if(e.getAction()==KeyEvent.ACTION_DOWN){
            if(desktopKeys.add(key))NativeInput.key(key,true);return true;
        }
        if(e.getAction()==KeyEvent.ACTION_UP){
            if(desktopKeys.remove(key))NativeInput.key(key,false);return true;
        }
        return false;
    }
    public static boolean desktopMouse(MotionEvent e){
        View v=desktopOverlay.get();InputDevice d=e.getDevice();
        if(v==null||!desktopEnabled(v.getContext())||d==null||sony(d)||!NativeInput.ready())return false;
        boolean relative=Build.VERSION.SDK_INT>=26&&(v.hasPointerCapture()||e.isFromSource(InputDevice.SOURCE_MOUSE_RELATIVE));
        if(!relative&&!e.isFromSource(InputDevice.SOURCE_MOUSE))return false;
        int action=e.getActionMasked();
        if(action==MotionEvent.ACTION_SCROLL)return false;
        if(action==MotionEvent.ACTION_CANCEL){releaseDesktopMouse();return true;}
        if(action!=MotionEvent.ACTION_DOWN&&action!=MotionEvent.ACTION_UP&&action!=MotionEvent.ACTION_MOVE&&action!=MotionEvent.ACTION_HOVER_MOVE&&action!=MotionEvent.ACTION_HOVER_ENTER&&action!=MotionEvent.ACTION_HOVER_EXIT&&action!=MotionEvent.ACTION_BUTTON_PRESS&&action!=MotionEvent.ACTION_BUTTON_RELEASE)return false;
        if(action==MotionEvent.ACTION_HOVER_EXIT){if(!relative)releaseDesktopMouse();return true;}
        GLSurfaceView surface=findGameSurface(v.getRootView());if(surface==null)return false;
        int[] pos=new int[2],sp=new int[2];v.getLocationOnScreen(pos);surface.getLocationOnScreen(sp);
        float left=sp[0]-pos[0],top=sp[1]-pos[1],right=left+Math.max(0,surface.getWidth()-1),bottom=top+Math.max(0,surface.getHeight()-1);
        cancelMouse();
        if(relative){
            if(!relativeInitialized){relativeX=(left+right)/2;relativeY=(top+bottom)/2;relativeInitialized=true;}
            if(action==MotionEvent.ACTION_MOVE||action==MotionEvent.ACTION_HOVER_MOVE){
                float dx=e.getX(),dy=e.getY();
                for(int i=0;i<e.getHistorySize();i++){dx+=e.getHistoricalX(i);dy+=e.getHistoricalY(i);}
                relativeX=clamp(relativeX+dx*mouseGain(v.getContext()),left,right);
                relativeY=clamp(relativeY+dy*mouseGain(v.getContext()),top,bottom);
            }
            moveScreen(v,surface,relativeX,relativeY);showRelativeCursor(v,relativeX,relativeY);
        }else{
            float x=clamp(e.getRawX()-pos[0],left,right),y=clamp(e.getRawY()-pos[1],top,bottom);
            relativeX=x;relativeY=y;relativeInitialized=true;hideRelativeCursor();
            if(Build.VERSION.SDK_INT>=24)v.setPointerIcon(PointerIcon.getSystemIcon(v.getContext(),PointerIcon.TYPE_ARROW));
            moveScreen(v,surface,x,y);
            if(relativeMouse(v.getContext())&&action==MotionEvent.ACTION_DOWN){
                v.setFocusableInTouchMode(true);
                if(v.requestFocus())v.requestPointerCapture();
            }
        }
        int next=e.getButtonState()&(MotionEvent.BUTTON_PRIMARY|MotionEvent.BUTTON_SECONDARY);
        if(action==MotionEvent.ACTION_DOWN&&next==0)next=MotionEvent.BUTTON_PRIMARY;
        if(action==MotionEvent.ACTION_UP)next=0;
        if(((desktopButtons^next)&MotionEvent.BUTTON_PRIMARY)!=0)NativeInput.mouse(0,(next&MotionEvent.BUTTON_PRIMARY)!=0);
        if(((desktopButtons^next)&MotionEvent.BUTTON_SECONDARY)!=0)NativeInput.mouse(1,(next&MotionEvent.BUTTON_SECONDARY)!=0);
        desktopButtons=next;
        return true;
    }
    private static void releaseDesktopMouse(){
        if((desktopButtons&MotionEvent.BUTTON_PRIMARY)!=0)NativeInput.mouse(0,false);
        if((desktopButtons&MotionEvent.BUTTON_SECONDARY)!=0)NativeInput.mouse(1,false);
        desktopButtons=0;
    }
    private static void releaseDesktop(){
        for(int key:desktopKeys)NativeInput.key(key,false);desktopKeys.clear();releaseDesktopMouse();
    }
    // Query platform capabilities without changing the system graphics driver.
    private static String graphicsCapabilities(Context c){
        android.content.pm.PackageManager pm=c.getPackageManager();
        String vk="";int level=-1;
        android.content.pm.FeatureInfo[] features=pm.getSystemAvailableFeatures();
        if(features!=null)for(android.content.pm.FeatureInfo f:features){
            if("android.hardware.vulkan.version".equals(f.name)){
                int version=f.version;
                vk=(version>>>22)+"."+((version>>>12)&1023)+"."+(version&4095);
            }
            if("android.hardware.vulkan.level".equals(f.name))level=f.version;
        }
        ActivityManager am=(ActivityManager)c.getSystemService(Context.ACTIVITY_SERVICE);
        String gl=am==null?"?":am.getDeviceConfigurationInfo().getGlEsVersion();
        String soc=Build.VERSION.SDK_INT>=31?Build.SOC_MANUFACTURER+" "+Build.SOC_MODEL:Build.HARDWARE;
        return Build.MANUFACTURER+" "+Build.MODEL+"\nAndroid "+Build.VERSION.RELEASE+" · "+soc+
            "\nOpenGL ES: "+gl+"\nVulkan: "+(vk.isEmpty()?tr(c,"No declarado","Not declared"):vk)+
            (level>=0?" · level "+level:"");
    }
    private static String graphicsProbe(Context c){
        // An isolated EGL context on a worker thread; not the engine context.
        android.opengl.EGLDisplay d=android.opengl.EGL14.eglGetDisplay(android.opengl.EGL14.EGL_DEFAULT_DISPLAY);
        android.opengl.EGLContext ctx=android.opengl.EGL14.EGL_NO_CONTEXT;
        android.opengl.EGLSurface surface=android.opengl.EGL14.EGL_NO_SURFACE;
        boolean initialized=false;
        try{
            int[] version=new int[2];
            if(d==android.opengl.EGL14.EGL_NO_DISPLAY||!android.opengl.EGL14.eglInitialize(d,version,0,version,1))throw new IllegalStateException("eglInitialize");
            initialized=true;
            int[] attrs={android.opengl.EGL14.EGL_SURFACE_TYPE,android.opengl.EGL14.EGL_PBUFFER_BIT,android.opengl.EGL14.EGL_RENDERABLE_TYPE,android.opengl.EGL14.EGL_OPENGL_ES2_BIT,android.opengl.EGL14.EGL_RED_SIZE,8,android.opengl.EGL14.EGL_GREEN_SIZE,8,android.opengl.EGL14.EGL_BLUE_SIZE,8,android.opengl.EGL14.EGL_NONE};
            android.opengl.EGLConfig[] configs=new android.opengl.EGLConfig[1];int[] count=new int[1];
            if(!android.opengl.EGL14.eglChooseConfig(d,attrs,0,configs,0,1,count,0)||count[0]==0)throw new IllegalStateException("eglChooseConfig");
            ctx=android.opengl.EGL14.eglCreateContext(d,configs[0],android.opengl.EGL14.EGL_NO_CONTEXT,new int[]{android.opengl.EGL14.EGL_CONTEXT_CLIENT_VERSION,2,android.opengl.EGL14.EGL_NONE},0);
            surface=android.opengl.EGL14.eglCreatePbufferSurface(d,configs[0],new int[]{android.opengl.EGL14.EGL_WIDTH,8,android.opengl.EGL14.EGL_HEIGHT,8,android.opengl.EGL14.EGL_NONE},0);
            if(ctx==android.opengl.EGL14.EGL_NO_CONTEXT||surface==android.opengl.EGL14.EGL_NO_SURFACE||!android.opengl.EGL14.eglMakeCurrent(d,surface,surface,ctx))throw new IllegalStateException("eglMakeCurrent");
            String renderer=android.opengl.GLES20.glGetString(android.opengl.GLES20.GL_RENDERER);
            String vendor=android.opengl.GLES20.glGetString(android.opengl.GLES20.GL_VENDOR);
            String api=android.opengl.GLES20.glGetString(android.opengl.GLES20.GL_VERSION);
            String result="GL_RENDERER: "+renderer+"\nGL_VENDOR: "+vendor+"\nGL_VERSION: "+api;
            android.util.Log.i("ZSRender","EGL test: "+result.replace('\n',' '));
            return result;
        }catch(RuntimeException e){return "EGL: "+e.getMessage()+" (0x"+Integer.toHexString(android.opengl.EGL14.eglGetError())+")";}
        finally{
            if(initialized){
                android.opengl.EGL14.eglMakeCurrent(d,android.opengl.EGL14.EGL_NO_SURFACE,android.opengl.EGL14.EGL_NO_SURFACE,android.opengl.EGL14.EGL_NO_CONTEXT);
                if(surface!=android.opengl.EGL14.EGL_NO_SURFACE)android.opengl.EGL14.eglDestroySurface(d,surface);
                if(ctx!=android.opengl.EGL14.EGL_NO_CONTEXT)android.opengl.EGL14.eglDestroyContext(d,ctx);
                android.opengl.EGL14.eglReleaseThread();
                // Avoid eglTerminate: the process can share this display with other contexts.
            }
        }
    }
    private static void copyText(Context c,String label,String value){
        android.content.ClipboardManager cb=(android.content.ClipboardManager)c.getSystemService(Context.CLIPBOARD_SERVICE);
        if(cb!=null){cb.setPrimaryClip(ClipData.newPlainText(label,value));Toast.makeText(c,tr(c,"Copiado","Copied"),Toast.LENGTH_SHORT).show();}
    }
    private static boolean pressAnimations=true,haptics=true;
    private static int hapticStrength=0;
    private static final android.graphics.Paint hudPaint=new android.graphics.Paint(3);
    public static Paint texturePaint(){return hudPaint;}
    public static RectF pressedBounds(RectF r,boolean pressed){
        if(!pressed||!pressAnimations)return r;
        RectF out=new RectF(r);out.inset(r.width()*.035f,r.height()*.035f);return out;
    }
    public static float pressedAlpha(float value,boolean pressed){
        return pressed&&pressAnimations?Math.min(1f,value*1.18f):value;
    }
    public static void touchFeedback(View v){
        if(!haptics)return;
        // Android haptic effects respect the user's system vibration setting.
        // Strength is an effect selection, not guaranteed hardware amplitude.
        int type=hapticStrength==0?HapticFeedbackConstants.CLOCK_TICK:hapticStrength==1?HapticFeedbackConstants.VIRTUAL_KEY:HapticFeedbackConstants.LONG_PRESS;
        v.performHapticFeedback(type);
    }
    private static int renderHeight(Context c){
        return prefs(c).getInt("render_height",0);
    }
    // Conservative first-run tier: RAM and CPU count select only a starting point.
    // Actual in-game frame delivery can lower or raise it later when EGL timestamps work.
    private static int initialAutoHeight(Context c){
        ActivityManager am=(ActivityManager)c.getSystemService(Context.ACTIVITY_SERVICE);
        ActivityManager.MemoryInfo info=new ActivityManager.MemoryInfo();
        if(am!=null)am.getMemoryInfo(info);
        long ram=info.totalMem;
        if(ram<=0)return 720;
        int cores=Math.max(1,Runtime.getRuntime().availableProcessors());
        boolean low=am!=null&&am.isLowRamDevice();
        if(low||(ram>0&&ram<4L*1024L*1024L*1024L)||cores<=4)return 540;
        if((ram>0&&ram<6L*1024L*1024L*1024L)||cores<=6)return 720;
        return 900;
    }
    private static int initialAutoCeiling(Context c){
        int start=initialAutoHeight(c);
        return start<=540?720:start<=720?900:1080;
    }
    private static int lowerAutoHeight(int h){
        if(h>900)return 900;if(h>720)return 720;if(h>540)return 540;if(h>360)return 360;return 360;
    }
    private static int raiseAutoHeight(int h,int ceiling){
        if(h<540)return Math.min(540,ceiling);
        if(h<720)return Math.min(720,ceiling);
        if(h<900)return Math.min(900,ceiling);
        return Math.min(1080,ceiling);
    }
    // Renderer strings are read from the actual game EGL context, not guessed from the model name.
    // Unknown GPUs keep the RAM/CPU starting tier and are left to measured adaptation.
    private static int rendererAutoCap(String renderer){
        if(renderer==null)return 0;
        String r=renderer.toLowerCase(Locale.ROOT);
        if(r.contains("swiftshader")||r.contains("llvmpipe")||r.contains("software rasterizer"))return 360;
        Matcher adreno=Pattern.compile("adreno\\s*(?:\\(tm\\)\\s*)?(\\d+)",Pattern.CASE_INSENSITIVE).matcher(r);
        if(adreno.find()){
            int model;
            try{model=Integer.parseInt(adreno.group(1));}catch(NumberFormatException e){return 0;}
            return model<615?540:model<700?720:1080;
        }
        Matcher mali=Pattern.compile("mali[- ]?g(\\d+)",Pattern.CASE_INSENSITIVE).matcher(r);
        if(mali.find()){
            int model;
            try{model=Integer.parseInt(mali.group(1));}catch(NumberFormatException e){return 0;}
            return model<70?720:1080;
        }
        return 0;
    }
    private static int refreshTarget(Context c){
        int requested=prefs(c).getInt("refresh_target",60);
        return prefs(c).getBoolean("experimental_high_refresh",false)&&(requested==90||requested==120)?requested:60;
    }
    private static void applyRefresh(Activity a,int target){
        Window win=a.getWindow();WindowManager.LayoutParams lp=win.getAttributes();
        Display display=a.getWindowManager().getDefaultDisplay();
        if(target==0){lp.preferredDisplayModeId=0;lp.preferredRefreshRate=0;win.setAttributes(lp);return;}
        Display.Mode current=display.getMode(),best=null;
        for(Display.Mode mode:display.getSupportedModes()){
            if(mode.getPhysicalWidth()!=current.getPhysicalWidth()||mode.getPhysicalHeight()!=current.getPhysicalHeight())continue;
            if(best==null||Math.abs(mode.getRefreshRate()-target)<Math.abs(best.getRefreshRate()-target))best=mode;
        }
        if(best!=null){lp.preferredDisplayModeId=best.getModeId();lp.preferredRefreshRate=best.getRefreshRate();win.setAttributes(lp);}
    }
    private static int thermal(Context c){
        if(Build.VERSION.SDK_INT<29)return -1;
        PowerManager pm=(PowerManager)c.getSystemService(Context.POWER_SERVICE);
        return pm==null?-1:pm.getCurrentThermalStatus();
    }
    private static String thermalName(Context c,int t){
        if(t<0)return tr(c,"No disponible","Unavailable");
        if(t>=PowerManager.THERMAL_STATUS_EMERGENCY)return tr(c,"Emergencia","Emergency");
        if(t>=PowerManager.THERMAL_STATUS_CRITICAL)return tr(c,"Crítico","Critical");
        if(t>=PowerManager.THERMAL_STATUS_SEVERE)return tr(c,"Alto","High");
        if(t>=PowerManager.THERMAL_STATUS_MODERATE)return tr(c,"Moderado","Moderate");
        if(t>=PowerManager.THERMAL_STATUS_LIGHT)return tr(c,"Leve","Light");
        return tr(c,"Normal","Normal");
    }
    private static long runtimeStat(String key){
        try{return Long.parseLong(Debug.getRuntimeStat(key));}
        catch(Exception e){return -1;}
    }
    private static String performanceReport(Context c){
        ActivityManager am=(ActivityManager)c.getSystemService(Context.ACTIVITY_SERVICE);
        ActivityManager.MemoryInfo memory=new ActivityManager.MemoryInfo();
        if(am!=null)am.getMemoryInfo(memory);
        String renderer=prefs(c).getString("last_game_gl_renderer","No detectado");
        String backend=prefs(c).getString("last_game_gl_backend","No verificado");
        String cpu=latestPerformanceMetrics;
        return "ZERO Sievert · Informe de rendimiento · 0.6.2.1-recovery\n"+
            "PID: "+android.os.Process.myPid()+"\n"+
            "Última entrada: "+latestAimTrace+"\n"+
            "Dispositivo: "+Build.MANUFACTURER+" "+Build.MODEL+"\n"+
            "Android: "+Build.VERSION.RELEASE+" (API "+Build.VERSION.SDK_INT+")\n"+
            "ABI: "+android.text.TextUtils.join(", ",Build.SUPPORTED_ABIS)+"\n"+
            "Núcleos visibles: "+Runtime.getRuntime().availableProcessors()+"\n"+
            "RAM total/disponible: "+(memory.totalMem/1048576L)+"/"+(memory.availMem/1048576L)+" MB\n"+
            "FPS enviados EGL: "+latestGameFps+"\n"+
            "CPU: "+cpu+"\n"+
            "GPU renderer: "+renderer+"\n"+
            "Backend: "+backend+"\n"+
            "EGL: "+prefs(c).getString("last_game_egl_size","—")+
            " · viewport: "+prefs(c).getString("last_game_gl_viewport","—")+
            " · "+prefs(c).getString("last_game_gl_target","FBO —")+"\n"+
            "Resolución automática: "+prefs(c).getInt("auto_render_height",0)+"p\n"+
            "Temperatura: "+thermalName(c,thermal(c))+"\n"+
            "GPU frame-time: no disponible en esta versión; no se infiere a partir del FPS.";
    }

    // Do not mutate the user's saved layout when a physical controller connects.
    private static final WeakHashMap<View,HudWatch> hudWatches=new WeakHashMap<>();
    // Screen modes are stored independently of the control layout.
    // "native" requests a full-size render surface, not a fabricated FOV change.
    private static final WeakHashMap<View,ScreenWatch> screenWatches=new WeakHashMap<>();
    private static String screenMode(Context c){return prefs(c).getString("screen_mode","original");}
    private static GLSurfaceView findGameSurface(View v){
        if(v instanceof GLSurfaceView)return (GLSurfaceView)v;
        if(v instanceof ViewGroup){ViewGroup g=(ViewGroup)v;for(int i=0;i<g.getChildCount();i++){GLSurfaceView found=findGameSurface(g.getChildAt(i));if(found!=null)return found;}}
        return null;
    }
    private static void immersive(Activity a){
        Window win=a.getWindow();
        win.addFlags(WindowManager.LayoutParams.FLAG_FULLSCREEN);
        if(Build.VERSION.SDK_INT>=28){
            WindowManager.LayoutParams lp=win.getAttributes();
            lp.layoutInDisplayCutoutMode=Build.VERSION.SDK_INT>=30?3:1;
            win.setAttributes(lp);
        }
        if(Build.VERSION.SDK_INT>=30){
            win.setDecorFitsSystemWindows(false);
            WindowInsetsController c=win.getInsetsController();
            if(c!=null){c.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);c.hide(WindowInsets.Type.systemBars());}
        }else win.getDecorView().setSystemUiVisibility(5894);
    }
    // Report the backend observed in the game context, never infer it from SoC or OS.
    private static String graphicsBackend(String renderer){
        if(renderer==null||renderer.trim().isEmpty())return "";
        String r=renderer.toLowerCase(Locale.ROOT);
        if(r.contains("angle"))return r.contains("vulkan")?"Vulkan (ANGLE)":r.contains("opengl")?"OpenGL ES (ANGLE)":"ANGLE (backend ?)";
        return "OpenGL ES";
    }
    private static native long[] readEglFrame();
    private static boolean meterLoaded,meterUnavailable;
    private static synchronized long[] frameSample(){
        if(meterUnavailable)return null;
        try{
            if(!meterLoaded){System.loadLibrary("zs_frame_meter");meterLoaded=true;}
            return readEglFrame();
        }catch(LinkageError|RuntimeException e){meterUnavailable=true;android.util.Log.w("ZSRender","EGL frame meter unavailable",e);return null;}
    }
    private static final class ScreenWatch implements View.OnLayoutChangeListener, SurfaceHolder.Callback{
        final WeakReference<View> overlay;
        GLSurfaceView surface;
        ViewGroup.LayoutParams initial;
        int initialW,initialH,initialGravity;
        int lastW=-1,lastH=-1,lastHeight=-1,lastRefresh=-1;
        String lastMode="";
        int thermalCap;
        int thermalClearCount;
        int autoHeight,autoMaxHeight,autoBadSamples,autoGoodSamples;
        long autoLastAdjust;
        int surfaceRefresh=-1;
        TextView monitor;
        long lastFrameCount,lastFrameTime,lastFrameSurface;
        long lastMetricWallNs,lastGlCpuNs=-1,lastProcessCpuNs=-1,lastGcCount=-1,lastGcTimeMs=-1,lastPerfLogMs;
        String cpuText="CPU esperando muestra";
        boolean samplePending;
        long sampleEpoch, probeEpoch, nextMetricAt, settleUntil;
        void resetSampling(){
            sampleEpoch++;samplePending=false;probeEpoch++;glProbePending=false;
            lastFrameTime=0;lastMetricWallNs=0;lastGlCpuNs=-1;lastProcessCpuNs=-1;
            lastGcCount=-1;lastGcTimeMs=-1;nextMetricAt=0;autoBadSamples=0;autoGoodSamples=0;
        }
        String fpsText="— FPS", activeBackend="", eglSize="", glViewport="", glTarget="";
        boolean glProbePending;
        long nextGlProbe;
        final Runnable tick=new Runnable(){public void run(){View v=overlay.get();if(v==null||!v.isAttachedToWindow())return;update();updateMonitor(v);handler.postDelayed(this,1000);}};
        void stop(){resetSampling();if(surface!=null)surface.getHolder().removeCallback(this);handler.removeCallbacks(tick);if(monitor!=null&&monitor.getParent() instanceof ViewGroup)((ViewGroup)monitor.getParent()).removeView(monitor);monitor=null;}
        void updateCpuMetrics(Context c,long wallNs,long glCpuNs,long processCpuNs,long gcCount,long gcTimeMs,long queueWaitNs,long nativeHeapBytes,long javaHeapBytes){
            double glPct=-1,processPct=-1;
            long gcDelta=-1,gcTimeDelta=-1;
            if(lastMetricWallNs>0&&wallNs>lastMetricWallNs){
                long elapsed=wallNs-lastMetricWallNs;
                if(glCpuNs>=0&&lastGlCpuNs>=0)glPct=100.0*Math.max(0,glCpuNs-lastGlCpuNs)/elapsed;
                if(processCpuNs>=0&&lastProcessCpuNs>=0){
                    int cores=Math.max(1,Runtime.getRuntime().availableProcessors());
                    processPct=100.0*Math.max(0,processCpuNs-lastProcessCpuNs)/(elapsed*cores);
                }
                if(gcCount>=0&&lastGcCount>=0)gcDelta=Math.max(0,gcCount-lastGcCount);
                if(gcTimeMs>=0&&lastGcTimeMs>=0)gcTimeDelta=Math.max(0,gcTimeMs-lastGcTimeMs);
            }
            String process=processPct<0?"Proceso —":String.format(Locale.ROOT,"Proceso %.0f%%",Math.min(100,processPct));
            String gl=glPct<0?"Hilo GL —":String.format(Locale.ROOT,"Hilo GL %.0f%%",Math.min(100,glPct));
            String gc=gcDelta<0?"GC Java —":"GC Java +"+gcDelta+"/"+gcTimeDelta+"ms";
            cpuText=process+" · "+gl+" · cola GL "+String.format(Locale.ROOT,"%.1f",queueWaitNs/1e6)+"ms · "+gc+
                " · heap nativo "+String.format(Locale.ROOT,"%.0f",nativeHeapBytes/1048576.0)+"MB · Java "+String.format(Locale.ROOT,"%.0f",javaHeapBytes/1048576.0)+"MB";
            latestPerformanceMetrics=cpuText;
            long logNow=SystemClock.elapsedRealtime();
            if(logNow-lastPerfLogMs>=5000){android.util.Log.i("ZSPerf",cpuText);lastPerfLogMs=logNow;}
            lastMetricWallNs=wallNs;lastGlCpuNs=glCpuNs;lastProcessCpuNs=processCpuNs;lastGcCount=gcCount;lastGcTimeMs=gcTimeMs;
        }
        void updateMonitor(View v){
            Context c=v.getContext();
            boolean fps=prefs(c).getBoolean("fps_monitor",false);
            boolean adaptive=prefs(c).getBoolean("auto_performance",false);
            boolean metrics=prefs(c).getBoolean("performance_monitor",true);
            boolean api=prefs(c).getBoolean("api_monitor",true);
            boolean enabled=fps||metrics||api||adaptive;
            if(!enabled){
                lastFrameTime=0;lastMetricWallNs=0;lastGlCpuNs=-1;lastProcessCpuNs=-1;lastGcCount=-1;lastGcTimeMs=-1;
                if(monitor!=null&&monitor.getParent() instanceof ViewGroup)((ViewGroup)monitor.getParent()).removeView(monitor);
                monitor=null;return;
            }
            if(monitor==null&&v.getParent() instanceof FrameLayout){
                monitor=new TextView(c);monitor.setTextSize(10);monitor.setTextColor(TEXT);monitor.setBackgroundColor(0x990c100c);
                monitor.setPadding(7,3,7,3);monitor.setClickable(false);
                FrameLayout.LayoutParams lp=new FrameLayout.LayoutParams(-2,-2,Gravity.TOP|Gravity.CENTER_HORIZONTAL);
                lp.topMargin=dp(c,29);((FrameLayout)v.getParent()).addView(monitor,lp);
            }
            // Sample on the game's own GL thread. No separate rendering context or synthetic FPS estimate.
            if(surface!=null){
                if((fps||adaptive||metrics)&&v.hasWindowFocus()&&surface.getHolder().getSurface().isValid()&&!samplePending){
                    samplePending=true;
                    final long epoch=sampleEpoch;
                    final boolean takeMetrics=SystemClock.elapsedRealtime()>=nextMetricAt;
                    if(takeMetrics)nextMetricAt=SystemClock.elapsedRealtime()+5000;
                    final GLSurfaceView current=surface;
                    final long queuedAt=SystemClock.elapsedRealtimeNanos();
                    current.queueEvent(()->{
                        long callbackAt=SystemClock.elapsedRealtimeNanos();
                        long glCpuNs=takeMetrics?Debug.threadCpuTimeNanos():-1;
                        long queueWaitNs=Math.max(0,callbackAt-queuedAt);
                        long[] result=frameSample();
                        long now=callbackAt;
                        handler.post(()->{
                            if(epoch!=sampleEpoch)return;
                            samplePending=false;
                            View overlayView=overlay.get();
                            if(surface!=current||overlayView==null||!overlayView.isAttachedToWindow()||!overlayView.hasWindowFocus()){
                                lastFrameTime=0;lastMetricWallNs=0;lastGlCpuNs=-1;lastProcessCpuNs=-1;lastGcCount=-1;lastGcTimeMs=-1;return;
                            }
                            if(takeMetrics){
                                Runtime runtime=Runtime.getRuntime();
                                updateCpuMetrics(overlayView.getContext(),callbackAt,glCpuNs,android.os.Process.getElapsedCpuTime()*1000000L,
                                    runtimeStat("art.gc.gc-count"),runtimeStat("art.gc.gc-time"),queueWaitNs,
                                    Debug.getNativeHeapAllocatedSize(),runtime.totalMemory()-runtime.freeMemory());
                            }
                            if(result==null){
                                fpsText=tr(overlayView.getContext(),"FPS no disponible","FPS unavailable");
                                latestGameFps=fpsText;
                                if(takeMetrics)android.util.Log.i("ZSFrame","EGL FPS unavailable: driver does not supply usable frame IDs");
                                lastFrameTime=0;return;
                            }
                            float rate=-1f;
                            fpsText="— FPS";
                            if(lastFrameTime>0&&lastFrameSurface==result[0]&&result[1]>=lastFrameCount&&now>lastFrameTime){
                                double measured=(result[1]-lastFrameCount)*1e9/(now-lastFrameTime);
                                if(measured>=0&&measured<=240){
                                    rate=(float)measured;
                                    fpsText=String.format(Locale.ROOT,"%.0f FPS",measured);
                                }
                            }else fpsText="— FPS";
                            if(adaptive&&rate>=0&&queueWaitNs<100000000L&&SystemClock.elapsedRealtime()>=settleUntil)adaptResolution(rate,overlayView.getContext());
                            latestGameFps=fpsText;
                            if(takeMetrics)android.util.Log.i("ZSFrame",rate>=0?String.format(Locale.ROOT,"EGL submitted FPS=%.1f (not display or simulation FPS)",rate):"EGL FPS: insufficient sample");
                            lastFrameSurface=result[0];lastFrameCount=result[1];lastFrameTime=now;
                        });
                    });
                }else if(!(fps||adaptive||metrics)||!v.hasWindowFocus()){
                    lastFrameTime=0;fpsText="— FPS";
                }
            }
            if(monitor!=null&&surface!=null){
                ArrayList<String> parts=new ArrayList<>();
                if(fps)parts.add(fpsText);
                if(adaptive)parts.add(tr(c,"Auto ","Auto ")+prefs(c).getInt("auto_render_height",autoHeight)+"p");
                if(metrics){
                    Rect frame=surface.getHolder().getSurfaceFrame();
                    Display display=v.getDisplay();
                    String hz=display==null?"?":String.format(Locale.ROOT,"%.0f",display.getRefreshRate());
                    String detail="Surface "+frame.width()+"×"+frame.height()+"  |  "+hz+" Hz  |  "+thermalName(c,thermal(c));
                    if(prefs(c).getBoolean("resolution_diagnostics",false)){
                        detail+="\nEGL "+(eglSize.isEmpty()?"—":eglSize)+" | GL viewport "+(glViewport.isEmpty()?"—":glViewport)+" | "+(glTarget.isEmpty()?"FBO —":glTarget);
                    }
                    detail+="\n"+cpuText;
                    parts.add(detail);
                }
                if(api)parts.add(activeBackend.isEmpty()?tr(c,"API sin verificar","API unverified"):activeBackend);
                String text=android.text.TextUtils.join("  |  ",parts);
                if(!android.text.TextUtils.equals(monitor.getText(),text))monitor.setText(text);
            }
        }
        ScreenWatch(View v){
            overlay=new WeakReference<>(v);
            autoHeight=initialAutoHeight(v.getContext());
            autoMaxHeight=initialAutoCeiling(v.getContext());
            prefs(v.getContext()).edit().putInt("auto_render_height",autoHeight).apply();
        }
        void adaptResolution(float rate,Context c){
            if(!prefs(c).getBoolean("auto_performance",false))return;
            long now=SystemClock.elapsedRealtime();
            if(rate<50f){autoBadSamples++;autoGoodSamples=0;}
            else if(rate>=57f){autoGoodSamples++;autoBadSamples=0;}
            else{autoBadSamples=0;autoGoodSamples=0;}
            if(autoBadSamples>=8&&now-autoLastAdjust>=8000){
                int next=lowerAutoHeight(autoHeight);
                if(next<autoHeight){
                    autoHeight=next;autoLastAdjust=now;
                    prefs(c).edit().putInt("auto_render_height",autoHeight).apply();
                    android.util.Log.i("ZSRender","Auto resolution downshift: "+autoHeight+"p at "+String.format(Locale.ROOT,"%.1f",rate)+" FPS");
                }
                autoBadSamples=0;
            }else if(autoGoodSamples>=30&&now-autoLastAdjust>=30000){
                int next=raiseAutoHeight(autoHeight,autoMaxHeight);
                if(next>autoHeight){
                    autoHeight=next;autoLastAdjust=now;
                    prefs(c).edit().putInt("auto_render_height",autoHeight).apply();
                    android.util.Log.i("ZSRender","Auto resolution recovery: "+autoHeight+"p at "+String.format(Locale.ROOT,"%.1f",rate)+" FPS");
                }
                autoGoodSamples=0;
            }
        }
        void applySurfaceRefresh(){
            View v=overlay.get();if(v==null||surface==null||Build.VERSION.SDK_INT<30)return;
            Surface target=surface.getHolder().getSurface();
            if(target==null||!target.isValid())return;
            int hz=refreshTarget(v.getContext());
            if(surfaceRefresh==hz)return;
            try{
                if(Build.VERSION.SDK_INT>=31)target.setFrameRate(hz,Surface.FRAME_RATE_COMPATIBILITY_DEFAULT,Surface.CHANGE_FRAME_RATE_ALWAYS);
                else target.setFrameRate(hz,Surface.FRAME_RATE_COMPATIBILITY_DEFAULT);
                surfaceRefresh=hz;
                android.util.Log.i("ZSRender","Game surface refresh request="+hz+" Hz");
            }catch(RuntimeException e){android.util.Log.w("ZSRender","Surface refresh request failed",e);}
        }
        void logGameGL(){
            if(surface==null||glProbePending||android.os.SystemClock.uptimeMillis()<nextGlProbe||!surface.getHolder().getSurface().isValid())return;
            glProbePending=true;nextGlProbe=android.os.SystemClock.uptimeMillis()+10000;
            final long epoch=probeEpoch;
            final GLSurfaceView gl=surface;
            gl.queueEvent(()->{
                String vendor=android.opengl.GLES20.glGetString(android.opengl.GLES20.GL_VENDOR);
                String renderer=android.opengl.GLES20.glGetString(android.opengl.GLES20.GL_RENDERER);
                String version=android.opengl.GLES20.glGetString(android.opengl.GLES20.GL_VERSION);
                // Read-only snapshot on the actual game GL thread, not the separate probe.
                int[] vp=new int[4],fb=new int[1],ew=new int[1],eh=new int[1];
                String size="",viewport="",target="";
                if(renderer!=null){
                    android.opengl.EGLDisplay display=android.opengl.EGL14.eglGetCurrentDisplay();
                    android.opengl.EGLSurface draw=android.opengl.EGL14.eglGetCurrentSurface(android.opengl.EGL14.EGL_DRAW);
                    if(display!=android.opengl.EGL14.EGL_NO_DISPLAY&&draw!=android.opengl.EGL14.EGL_NO_SURFACE&&
                        android.opengl.EGL14.eglQuerySurface(display,draw,android.opengl.EGL14.EGL_WIDTH,ew,0)&&
                        android.opengl.EGL14.eglQuerySurface(display,draw,android.opengl.EGL14.EGL_HEIGHT,eh,0)){
                        size=ew[0]+"×"+eh[0];
                    }
                    android.opengl.GLES20.glGetIntegerv(android.opengl.GLES20.GL_VIEWPORT,vp,0);
                    android.opengl.GLES20.glGetIntegerv(android.opengl.GLES20.GL_FRAMEBUFFER_BINDING,fb,0);
                    viewport=vp[2]+"×"+vp[3];target="FBO "+fb[0];
                }
                final String measuredEgl=size,measuredViewport=viewport,measuredTarget=target;
                handler.post(()->{
                    if(epoch!=probeEpoch)return;
                    glProbePending=false;
                    View v=overlay.get();
                    if(surface!=gl||v==null||!v.isAttachedToWindow()||!gl.getHolder().getSurface().isValid()||renderer==null)return;
                    String backend=graphicsBackend(renderer);
                    boolean changed=!backend.equals(activeBackend)||!measuredEgl.equals(eglSize)||!measuredViewport.equals(glViewport)||!measuredTarget.equals(glTarget);
                    boolean first=activeBackend.isEmpty();
                    activeBackend=backend;
                    if(first&&prefs(v.getContext()).getBoolean("auto_performance",false)){
                        int gpuCap=rendererAutoCap(renderer);
                        if(gpuCap>0){
                            autoMaxHeight=Math.min(autoMaxHeight,gpuCap);
                            autoHeight=Math.min(autoHeight,autoMaxHeight);
                            prefs(v.getContext()).edit().putInt("auto_render_height",autoHeight).apply();
                            android.util.Log.i("ZSRender","Detected GPU cap="+gpuCap+"p; auto ceiling="+autoMaxHeight+"p");
                        }
                    }
                    eglSize=measuredEgl;glViewport=measuredViewport;glTarget=measuredTarget;
                    android.content.Context context=v.getContext();
                    if(changed)prefs(context).edit().putString("last_game_gl_renderer",renderer).putString("last_game_gl_backend",activeBackend)
                        .putString("last_game_gl_vendor",vendor==null?"":vendor).putString("last_game_gl_version",version==null?"":version)
                        .putString("last_game_egl_size",eglSize).putString("last_game_gl_viewport",glViewport).putString("last_game_gl_target",glTarget).apply();
                });
                if(renderer==null)return;
                int[] rgba=new int[4];int[] enums={0x0d52,0x0d53,0x0d54,0x0d55};
                for(int i=0;i<4;i++)android.opengl.GLES20.glGetIntegerv(enums[i],rgba,i);
                android.util.Log.i("ZSRender","Game EGL="+measuredEgl+" viewport="+measuredViewport+" "+measuredTarget);
                android.util.Log.i("ZSRender","Game GL_VENDOR="+vendor+" GL_RENDERER="+renderer+" GL_VERSION="+version+" RGBA bits="+Arrays.toString(rgba));
            });
        }
        public void surfaceCreated(SurfaceHolder h){surfaceRefresh=-1;applySurfaceRefresh();}
        public void surfaceChanged(SurfaceHolder h,int format,int width,int height){
            surfaceRefresh=-1;applySurfaceRefresh();
            View v=overlay.get();if(v!=null)v.postDelayed(()->{if(surface!=null&&surface.getHolder()==h&&h.getSurface().isValid())logGameGL();},700);
        }
        public void surfaceDestroyed(SurfaceHolder h){resetSampling();surfaceRefresh=-1;lastFrameTime=0;lastMetricWallNs=0;lastGlCpuNs=-1;lastProcessCpuNs=-1;lastGcCount=-1;lastGcTimeMs=-1;fpsText="— FPS";cpuText="CPU esperando muestra";activeBackend="";eglSize="";glViewport="";glTarget="";glProbePending=false;nextGlProbe=0;}

        void update(){
            View v=overlay.get();if(v==null||!v.isAttachedToWindow())return;
            int w=v.getWidth(),h=v.getHeight();if(w<=0||h<=0)return;
            String mode=screenMode(v.getContext());
            View root=v.getRootView();
            GLSurfaceView found=surface;
            if(found==null||!found.isAttachedToWindow()||found.getRootView()!=root)found=findGameSurface(root);
            if(found==null)return;
            if(surface!=found){
                resetSampling();
                if(surface!=null)surface.getHolder().removeCallback(this);
                surface=found;surfaceRefresh=-1;activeBackend="";eglSize="";glViewport="";glTarget="";glProbePending=false;nextGlProbe=0;surface.getHolder().addCallback(this);initial=found.getLayoutParams();initialW=initial.width;initialH=initial.height;
                initialGravity=initial instanceof FrameLayout.LayoutParams?((FrameLayout.LayoutParams)initial).gravity:Gravity.NO_GRAVITY;
                lastMode="";lastW=-1;lastH=-1;
            }
            Context c=v.getContext();
            int requested=prefs(c).getBoolean("auto_performance",false)?autoHeight:renderHeight(c);
            int hz=refreshTarget(c);
            if(prefs(c).getBoolean("thermal_adaptive",true)){
                int level=thermal(c);
                if(level>=PowerManager.THERMAL_STATUS_EMERGENCY){thermalCap=360;thermalClearCount=0;}
                else if(level>=PowerManager.THERMAL_STATUS_CRITICAL){thermalCap=thermalCap==0?540:Math.min(thermalCap,540);thermalClearCount=0;}
                else if(level>=PowerManager.THERMAL_STATUS_SEVERE){thermalCap=thermalCap==0?720:Math.min(thermalCap,720);thermalClearCount=0;}
                else if(level>=PowerManager.THERMAL_STATUS_MODERATE){thermalCap=thermalCap==0?900:Math.min(thermalCap,900);thermalClearCount=0;}
                else if(level==PowerManager.THERMAL_STATUS_LIGHT){thermalClearCount=0;}
                else if(level==PowerManager.THERMAL_STATUS_NONE&&thermalCap>0){
                    if(++thermalClearCount>=15){thermalCap=0;thermalClearCount=0;}
                }
            }else{thermalCap=0;thermalClearCount=0;}
            int limit=thermalCap>0?(requested==0?thermalCap:Math.min(requested,thermalCap)):requested;
            applySurfaceRefresh();
            if(v.hasWindowFocus()&&(activeBackend.isEmpty()||prefs(c).getBoolean("resolution_diagnostics",false)))logGameGL();
            if(lastW==w&&lastH==h&&lastMode.equals(mode)&&lastHeight==limit&&lastRefresh==hz)return;
            if(v.getContext() instanceof Activity)applyRefresh((Activity)v.getContext(),hz);
            settleUntil=SystemClock.elapsedRealtime()+5000;
            autoBadSamples=0;autoGoodSamples=0;
            lastHeight=limit;lastRefresh=hz;
            String previous=lastMode;lastW=w;lastH=h;lastMode=mode;
            if("original".equals(mode)&&previous.isEmpty()&&limit==0)return;
            if(v.getContext() instanceof Activity&&!"original".equals(mode))immersive((Activity)v.getContext());
            ViewGroup.LayoutParams lp=surface.getLayoutParams();
            if("original".equals(mode)){
                lp.width=initialW;lp.height=initialH;
                if(lp instanceof FrameLayout.LayoutParams)((FrameLayout.LayoutParams)lp).gravity=initialGravity;
                if(limit==0)surface.getHolder().setSizeFromLayout();
                else{int sh=surface.getHeight()>0?surface.getHeight():h,sw=surface.getWidth()>0?surface.getWidth():Math.round(sh*16f/9f);int bh=Math.min(sh,limit);int bw=Math.max(16,Math.round(bh*sw/(float)Math.max(1,sh)));surface.getHolder().setFixedSize(bw,bh);}
            }else{
                lp.width=ViewGroup.LayoutParams.MATCH_PARENT;lp.height=ViewGroup.LayoutParams.MATCH_PARENT;
                if(lp instanceof FrameLayout.LayoutParams)((FrameLayout.LayoutParams)lp).gravity=Gravity.CENTER;
                if("stretch".equals(mode)){
                    // Render a 16:9 buffer and let Android scale it into the full destination.
                    // Keep the original renderer in control of its own camera.
                    int rh=limit==0?h:Math.min(h,limit);
                    int bw=Math.max(16,Math.min(w,Math.round(rh*16f/9f)));
                    int bh=Math.max(9,Math.round(bw*9f/16f));
                    surface.getHolder().setFixedSize(bw,bh);
                }else if(limit==0)surface.getHolder().setSizeFromLayout();else{int bh=Math.min(h,limit);surface.getHolder().setFixedSize(Math.max(16,Math.round(bh*w/(float)h)),bh);}
            }
            surface.setLayoutParams(lp);surface.requestRender();
            android.util.Log.i("ZSRender","Screen mode="+mode+" overlay="+w+"x"+h+" surface="+surface.getWidth()+"x"+surface.getHeight());
        }
        public void onLayoutChange(View v,int l,int t,int r,int b,int ol,int ot,int orr,int ob){update();}
    }
    public static void screenAttach(View v){
        screenDetach(v);ScreenWatch w=new ScreenWatch(v);screenWatches.put(v,w);
        v.addOnLayoutChangeListener(w);v.post(w.tick);
    }
    public static void screenDetach(View v){
        ScreenWatch w=screenWatches.remove(v);if(w!=null){v.removeOnLayoutChangeListener(w);w.stop();}
    }
    // Touch and physical mouse use separate input paths. Keep both virtual sticks.
    private static View aimSurface;
    private static float aimX,aimY;
    private static long lastAimTrace;
    private static boolean aimActive,aimNative,aimNativeDown;
    private static String latestAimTrace="Sin muestra táctil";
    private static float lastSentAimX=Float.NaN,lastSentAimY=Float.NaN;
    public static boolean directAim(View v){return !menuMode&&prefs(v.getContext()).getBoolean("absolute_touch_aim",true);}
    // Verified runner ABI: action, pointer id, view-local x/y, pointer count.
    // Bypass Java onTouchEvent's optional Thread.sleep; do not change the game engine.
    private static void nativeTouch(int action){
        if(action==MotionEvent.ACTION_DOWN){
            if(aimSurface==null||!aimSurface.isAttachedToWindow()||!NativeInput.ready())return;
            NativeInput.touch(action,aimX,aimY);
            aimNativeDown=true;lastSentAimX=aimX;lastSentAimY=aimY;
        }else if(aimNativeDown){
            if(action==MotionEvent.ACTION_MOVE&&aimX==lastSentAimX&&aimY==lastSentAimY)return;
            NativeInput.touch(action,aimX,aimY);
            lastSentAimX=aimX;lastSentAimY=aimY;
            if(action==MotionEvent.ACTION_UP||action==MotionEvent.ACTION_CANCEL)aimNativeDown=false;
        }
    }
    private static void endAim(boolean cancel){
        if(aimNativeDown)nativeTouch(cancel?MotionEvent.ACTION_CANCEL:MotionEvent.ACTION_UP);
        aimActive=false;aimNative=false;aimNativeDown=false;aimSurface=null;
        lastSentAimX=Float.NaN;lastSentAimY=Float.NaN;
    }
    public static void touchMouse(View v,int button,boolean down){
        if(directAim(v)){
            if(down){
                aimActive=true;
                aimNative=aimSurface!=null&&prefs(v.getContext()).getBoolean("aim_native_touch",true);
                if(aimNative)nativeTouch(MotionEvent.ACTION_DOWN);
            }else endAim(false);
            return;
        }
        mouse(button,down);
    }
    private static final int[] touchOverlayOrigin=new int[2],touchSurfaceOrigin=new int[2];
    private static View locateSurface(View overlay,View surface){
        return surface!=null&&surface.isAttachedToWindow()?surface:findGameSurface(overlay.getRootView());
    }
    public static void touchMoveScreen(View overlay,View surface,float x,float y){
        surface=locateSurface(overlay,surface);
        if(!directAim(overlay)){moveScreen(overlay,surface,x,y);return;}
        if(surface==null||surface.getWidth()<=0||surface.getHeight()<=0)return;
        overlay.getLocationOnScreen(touchOverlayOrigin);surface.getLocationOnScreen(touchSurfaceOrigin);
        float sx=clamp(x+touchOverlayOrigin[0]-touchSurfaceOrigin[0],0,surface.getWidth()-1);
        float sy=clamp(y+touchOverlayOrigin[1]-touchSurfaceOrigin[1],0,surface.getHeight()-1);
        boolean restart=aimActive&&aimSurface!=surface;
        if(restart)endAim(true);
        aimSurface=surface;aimX=sx;aimY=sy;
        if(restart){
            aimActive=true;aimNative=prefs(overlay.getContext()).getBoolean("aim_native_touch",true);
            if(aimNative)nativeTouch(MotionEvent.ACTION_DOWN);
        }
        boolean nativePath=aimActive?aimNative:prefs(overlay.getContext()).getBoolean("aim_native_touch",true);
        if(nativePath){
            if(aimActive)nativeTouch(MotionEvent.ACTION_MOVE);
        }else{
            if(prefs(overlay.getContext()).getBoolean("aim_framebuffer_coords",false)&&surface instanceof SurfaceView){
                Rect r=((SurfaceView)surface).getHolder().getSurfaceFrame();
                if(r.width()>0&&r.height()>0){sx=sx*r.width()/surface.getWidth();sy=sy*r.height()/surface.getHeight();}
            }
            move(sx,sy);
        }
        long now=SystemClock.uptimeMillis();
        if(now-lastAimTrace>=1000){
            lastAimTrace=now;
            latestAimTrace=String.format(Locale.ROOT,"path=%s raw=(%.1f,%.1f) view=(%.1f,%.1f) sent=(%.1f,%.1f) surface=%dx%d active=%s",nativePath?"runner-jni-touch":"mouse",x,y,aimX,aimY,sx,sy,surface.getWidth(),surface.getHeight(),aimActive);
            android.util.Log.i("ZSAim",latestAimTrace);
        }
    }
    public static void moveScreen(View overlay,View surface,float x,float y){
        surface=locateSurface(overlay,surface);
        if(surface==null){move(x,y);return;}
        if(surface.getWidth()<=0||surface.getHeight()<=0)return;
        overlay.getLocationOnScreen(touchOverlayOrigin);surface.getLocationOnScreen(touchSurfaceOrigin);
        float sx=clamp(x+touchOverlayOrigin[0]-touchSurfaceOrigin[0],0,surface.getWidth()-1);
        float sy=clamp(y+touchOverlayOrigin[1]-touchSurfaceOrigin[1],0,surface.getHeight()-1);
        // Menus and real mouse keep their previous framebuffer conversion.
        if(surface instanceof SurfaceView){
            Rect frame=((SurfaceView)surface).getHolder().getSurfaceFrame();
            if(frame.width()>0&&frame.height()>0){
                sx=sx*frame.width()/surface.getWidth();sy=sy*frame.height()/surface.getHeight();
            }
        }
        move(sx,sy);
    }

    private static boolean physicalPad(){
        for(int id:InputDevice.getDeviceIds()){
            InputDevice d=InputDevice.getDevice(id);
            if(d==null||d.isVirtual())continue;
            int src=d.getSources();
            if((src&InputDevice.SOURCE_GAMEPAD)==InputDevice.SOURCE_GAMEPAD||
               (src&InputDevice.SOURCE_JOYSTICK)==InputDevice.SOURCE_JOYSTICK)return true;
        }
        return false;
    }
    public static boolean hideTouch(View v){
        HudWatch w=hudWatches.get(v);
        return w!=null&&w.hidden;
    }
    public static void attachHud(View v){
        detachHud(v);desktopOverlay=new WeakReference<>(v);
        HudWatch w=new HudWatch(v);hudWatches.put(v,w);w.start();screenAttach(v);installMouseDispatch(v);
    }
    public static void detachHud(View v){
        if(desktopOverlay.get()==v){endAim(true);releaseDesktop();removeMouseDispatch(v);desktopOverlay.clear();}
        HudWatch w=hudWatches.remove(v);if(w!=null)w.stop();screenDetach(v);
    }
    private static final class HudWatch implements InputManager.InputDeviceListener{
        final WeakReference<View> view;final InputManager manager;
        boolean hidden,registered,lastWasPad,touchActive;
        HudWatch(View v){view=new WeakReference<>(v);manager=(InputManager)v.getContext().getSystemService(Context.INPUT_SERVICE);}
        void start(){if(manager!=null){manager.registerInputDeviceListener(this,handler);registered=true;}refresh();}
        void stop(){if(registered){manager.unregisterInputDeviceListener(this);registered=false;}}
        void refresh(){
            View v=view.get();if(v==null){stop();return;}
            boolean connected=physicalPad();
            if(!connected)lastWasPad=false;
            boolean next=connected&&lastWasPad&&!touchActive&&!prefs(v.getContext()).getBoolean("show_with_gamepad",false);
            if(hidden!=next){hidden=next;if(next)((TouchOverlay)v).releaseAll();v.invalidate();android.util.Log.i("ZSController",next?"Physical controller used; touch HUD hidden":"Touch HUD restored");}
        }
        boolean padDevice(InputDevice d){
            if(d==null||d.isVirtual())return false;
            int sources=d.getSources();
            return (sources&InputDevice.SOURCE_GAMEPAD)==InputDevice.SOURCE_GAMEPAD||
                (sources&InputDevice.SOURCE_JOYSTICK)==InputDevice.SOURCE_JOYSTICK;
        }
        void padUsed(){if(!touchActive){lastWasPad=true;refresh();}}
        void keyInput(KeyEvent e){
            if(e.getAction()!=KeyEvent.ACTION_DOWN||e.getRepeatCount()!=0||!padDevice(e.getDevice()))return;
            int key=e.getKeyCode();
            if(e.isFromSource(InputDevice.SOURCE_GAMEPAD)||e.isFromSource(InputDevice.SOURCE_JOYSTICK)||
               KeyEvent.isGamepadButton(key)||key==KeyEvent.KEYCODE_DPAD_UP||key==KeyEvent.KEYCODE_DPAD_DOWN||
               key==KeyEvent.KEYCODE_DPAD_LEFT||key==KeyEvent.KEYCODE_DPAD_RIGHT||key==KeyEvent.KEYCODE_DPAD_CENTER)padUsed();
        }
        void motionInput(MotionEvent e){
            int action=e.getActionMasked();
            if(e.isFromSource(InputDevice.SOURCE_TOUCHSCREEN)){
                if(action==MotionEvent.ACTION_DOWN){
                    touchActive=true;lastWasPad=false;refresh();
                }else if(action==MotionEvent.ACTION_UP||action==MotionEvent.ACTION_CANCEL){
                    touchActive=false;refresh();
                }
                return;
            }
            InputDevice d=e.getDevice();if(!padDevice(d))return;
            if(e.isFromSource(InputDevice.SOURCE_TOUCHPAD)&&action==MotionEvent.ACTION_DOWN){padUsed();return;}
            if(!e.isFromSource(InputDevice.SOURCE_JOYSTICK)||action!=MotionEvent.ACTION_MOVE)return;
            int[] axes={MotionEvent.AXIS_X,MotionEvent.AXIS_Y,MotionEvent.AXIS_Z,MotionEvent.AXIS_RZ,
                MotionEvent.AXIS_RX,MotionEvent.AXIS_RY,MotionEvent.AXIS_HAT_X,MotionEvent.AXIS_HAT_Y,
                MotionEvent.AXIS_LTRIGGER,MotionEvent.AXIS_RTRIGGER,MotionEvent.AXIS_BRAKE,MotionEvent.AXIS_GAS};
            for(int axis:axes){
                InputDevice.MotionRange range=d.getMotionRange(axis,e.getSource());
                if(range==null)continue;
                float value=e.getAxisValue(axis);
                boolean trigger=axis==MotionEvent.AXIS_LTRIGGER||axis==MotionEvent.AXIS_RTRIGGER||
                    axis==MotionEvent.AXIS_BRAKE||axis==MotionEvent.AXIS_GAS;
                float center=trigger?range.getMin():0f;
                float scale=Math.max(Math.abs(range.getMax()-center),Math.abs(range.getMin()-center));
                if(Math.abs(value-center)>Math.max(range.getFlat(),scale*.22f)){padUsed();return;}
            }
        }
        public void onInputDeviceAdded(int id){refresh();}
        public void onInputDeviceRemoved(int id){refresh();}
        public void onInputDeviceChanged(int id){refresh();}
    }
    // Non-destructive render refresh after system overlays (including screenshots).
    // Never recreate the Activity, reset the EGL context, or change the game's lighting.
    public static void windowFocus(View v,boolean hasFocus){
        android.util.Log.i("ZSRender","Game window focus="+hasFocus);
        if(!hasFocus){endAim(true);ScreenWatch sw=screenWatches.get(v);if(sw!=null)sw.resetSampling();releaseDesktop();HudWatch watch=hudWatches.get(v);if(watch!=null)watch.touchActive=false;if(Build.VERSION.SDK_INT>=26&&v.hasPointerCapture())v.releasePointerCapture();hideRelativeCursor();relativeInitialized=false;return;}
        HudWatch w=hudWatches.get(v);if(w!=null)w.refresh();
        ScreenWatch sw=screenWatches.get(v);if(sw!=null){sw.lastW=-1;sw.surfaceRefresh=-1;sw.update();}
        WeakReference<View> ref=new WeakReference<>(v);
        Runnable refresh=()->{
            View overlay=ref.get();if(overlay==null||!overlay.isAttachedToWindow()||!overlay.hasWindowFocus())return;
            View root=overlay.getRootView();redrawSurface(root);
            overlay.postInvalidateOnAnimation();
        };
        handler.post(refresh);handler.postDelayed(refresh,150);handler.postDelayed(refresh,500);
    }
    private static void redrawSurface(View v){
        if(v instanceof GLSurfaceView){((GLSurfaceView)v).requestRender();return;}
        if(v instanceof SurfaceView||v instanceof TextureView)v.postInvalidateOnAnimation();
        if(v instanceof ViewGroup){ViewGroup g=(ViewGroup)v;for(int i=0;i<g.getChildCount();i++)redrawSurface(g.getChildAt(i));}
    }

    // DualShock 4: use absolute touchpad coordinates only; never infer a side from relative mouse motion.
    private static int sonyTouchDevice=-1,sonyTouchAction=-1;
    private static float sonyStartX,sonyStartY;
    private static long sonyStartTime;
    private static boolean sonyMoved;
    private static boolean sony(InputDevice d){
        if(d==null)return false;
        String n=d.getName().toLowerCase(Locale.ROOT);
        return d.getVendorId()==0x054c||n.contains("dualshock")||n.contains("dualsense");
    }
    public static boolean sonyTouch(MotionEvent e){
        InputDevice d=e.getDevice();
        if(!sony(d)||!e.isFromSource(InputDevice.SOURCE_TOUCHPAD))return false;
        InputDevice.MotionRange rx=d.getMotionRange(MotionEvent.AXIS_X,e.getSource());
        InputDevice.MotionRange ry=d.getMotionRange(MotionEvent.AXIS_Y,e.getSource());
        if(rx==null||rx.getRange()<=0){android.util.Log.w("ZSController","Sony touchpad has no absolute X range");return false;}
        float x=(e.getX()-rx.getMin())/rx.getRange();
        float y=ry!=null&&ry.getRange()>0?(e.getY()-ry.getMin())/ry.getRange():0;
        if(x<-.05f||x>1.05f)return false;
        int action=e.getActionMasked();
        if(action==MotionEvent.ACTION_DOWN){
            sonyTouchDevice=d.getId();sonyTouchAction=x<.5f?KeyEvent.KEYCODE_BUTTON_SELECT:KeyEvent.KEYCODE_DPAD_RIGHT;
            sonyStartX=x;sonyStartY=y;sonyStartTime=e.getEventTime();sonyMoved=false;return true;
        }
        if(sonyTouchDevice!=d.getId())return true;
        if(action==MotionEvent.ACTION_MOVE){
            if(Math.abs(x-sonyStartX)>.15f||Math.abs(y-sonyStartY)>.15f||e.getPointerCount()>1)sonyMoved=true;
        }else if(action==MotionEvent.ACTION_POINTER_DOWN){sonyMoved=true;}
        else if(action==MotionEvent.ACTION_UP){
            if(!sonyMoved&&e.getEventTime()-sonyStartTime<650&&sonyTouchAction>=0){
                final int key=sonyTouchAction;
                ControllerBridge.button(key,true);
                handler.postDelayed(()->ControllerBridge.button(key,false),100);
                android.util.Log.i("ZSController","Sony touchpad absolute tap -> "+key);
            }
            sonyTouchDevice=-1;sonyTouchAction=-1;
        }else if(action==MotionEvent.ACTION_CANCEL){sonyTouchDevice=-1;sonyTouchAction=-1;}
        return true;
    }

    private static float px,py,sx,sy;
    private static boolean pending,dragging,contextSent;
    private static int actualButton=-1;
    private static final Runnable HOLD=new Runnable(){public void run(){
        if(pending){pending=false;contextSent=true;NativeInput.mouse(1,true);NativeInput.mouse(1,false);}
    }};
    private static android.content.SharedPreferences prefs(Context c){return c.getSharedPreferences(PREF,0);}
    public static void prepare(Context c){
        android.util.Log.i("ZSBuild","0.6.2.1-recovery · PID="+android.os.Process.myPid());
        menuLayout=readMenu(c); globalOpacity=prefs(c).getFloat("opacity",1f);
        pressAnimations=prefs(c).getBoolean("press_animations",true);haptics=prefs(c).getBoolean("haptics",true);hapticStrength=prefs(c).getInt("haptic_strength",0);
        viewportW=prefs(c).getInt("width",1536); viewportH=prefs(c).getInt("height",716);
    }
    public static void viewport(View v,int w,int h){
        if(w>0 && h>0){viewportW=w;viewportH=h;prefs(v.getContext()).edit().putInt("width",w).putInt("height",h).apply();}
        if(Build.VERSION.SDK_INT>=24) v.setPointerIcon(PointerIcon.getSystemIcon(v.getContext(),desktopEnabled(v.getContext())?PointerIcon.TYPE_ARROW:PointerIcon.TYPE_NULL));
    }
    private static int dp(Context c,float n){return Math.round(n*c.getResources().getDisplayMetrics().density);}
    private static boolean direction(int i){return i>=12&&i<=15;}
    private static boolean menuControl(int i){return i==0||i==8||direction(i)||i==16||i==20;}
    private static void group(ControlLayout l){
        for(int i=13;i<=15;i++){l.items[i].visible=l.items[12].visible;l.items[i].size=l.items[12].size;l.items[i].opacity=l.items[12].opacity;}
    }
    private static ControlLayout defaultMenu(){
        ControlLayout l=new ControlLayout();
        for(int i=0;i<l.items.length;i++)l.items[i].visible=menuControl(i);
        place(l,0,.09f,.79f,.72f);
        place(l,12,.23f,.65f,1.1f);
        place(l,8,.91f,.76f,1.12f);
        place(l,16,.87f,.085f,.85f);
        place(l,20,.96f,.085f,.85f);
        group(l);return l;
    }
    private static void place(ControlLayout l,int i,float x,float y,float s){
        l.items[i].x=x;l.items[i].y=y;l.items[i].size=s;
    }
    private static ControlLayout readMenu(Context c){
        ControlLayout l=defaultMenu();
        try{
            JSONObject j=new JSONObject(prefs(c).getString("menu","{}"));
            for(int i=0;i<l.items.length;i++){
                if(!menuControl(i))continue;
                JSONObject p=j.optJSONObject(ControlLayout.DEFINITIONS[i].id);if(p==null)continue;
                ControlLayout.Placement q=l.items[i];
                q.x=clamp((float)p.optDouble("x",q.x),0,1);q.y=clamp((float)p.optDouble("y",q.y),0,1);
                q.size=clamp((float)p.optDouble("size",q.size),.6f,1.8f);
                q.opacity=clamp((float)p.optDouble("alpha",q.opacity),.1f,1f);q.visible=p.optBoolean("visible",q.visible);
            }
        }catch(Exception ignored){}
        group(l);return l;
    }
    private static void saveMenu(Context c,ControlLayout l){
        try{
            JSONObject j=new JSONObject();
            for(int i=0;i<l.items.length;i++){
                ControlLayout.Placement q=l.items[i];
                j.put(ControlLayout.DEFINITIONS[i].id,new JSONObject().put("x",q.x).put("y",q.y).put("size",q.size).put("alpha",q.opacity).put("visible",q.visible));
            }
            prefs(c).edit().putString("menu",j.toString()).apply();menuLayout=l;
        }catch(JSONException e){throw new IllegalStateException(e);}
    }
    public static ControlLayout activeLayout(ControlLayout combat){
        ControlLayout l=menuMode&&menuLayout!=null?menuLayout:combat;group(l);return l;
    }
    public static float alpha(float per){return clamp(per*globalOpacity,0,1);}
    private static float clamp(float v,float low,float high){return Math.max(low,Math.min(v,Math.max(low,high)));}
    /** Same geometry for the editor, draw and hit tests. One anchored D-pad. */
    public static RectF bounds(ControlLayout l,int i,float w,float h){
        if(!direction(i))return l.rawBounds(i,w,h);
        RectF r=l.rawBounds(12,w,h);float d=Math.min(r.width(),r.height());
        d=Math.min(d,Math.min(w,h)/3f);float x=clamp(r.centerX(),d*1.5f,w-d*1.5f);
        float y=clamp(r.centerY(),d*.5f,h-d*2.5f);
        if(i==13)y+=2*d;else if(i==14){x-=d;y+=d;}else if(i==15){x+=d;y+=d;}
        return new RectF(x-d/2,y-d/2,x+d/2,y+d/2);
    }
    // drawMode and menuTap both run on the Android UI thread.
    private static final Paint modePaint=new Paint(Paint.ANTI_ALIAS_FLAG);
    private static final RectF modeButton=new RectF();
    private static RectF modeBounds(View v){
        float s=Math.min(v.getWidth()/1536f,v.getHeight()/716f);
        modeButton.set(v.getWidth()*.5f-143*s,9*s,v.getWidth()*.5f-39*s,49*s);
        return modeButton;
    }
    public static void drawMode(View v,Canvas c){
        RectF r=modeBounds(v);Paint p=modePaint;p.setColor(0xc92a332a);c.drawRoundRect(r,9,9,p);
        p.setColor(ACCENT);p.setTextAlign(Paint.Align.CENTER);p.setTextSize(r.height()*.46f);
        c.drawText(menuMode?tr(v.getContext(),"MENÚ","MENU"):"HUD",r.centerX(),r.centerY()-(p.ascent()+p.descent())/2,p);
    }
    public static boolean menuTap(View v,float x,float y){
        if(!modeBounds(v).contains(x,y))return false;
        cancelMouse();menuMode=!menuMode;if(menuLayout==null)menuLayout=readMenu(v.getContext());v.invalidate();return true;
    }
    public static void move(float x,float y){
        px=x;py=y;NativeInput.move(x,y);
        if(menuMode&&pending&&Math.hypot(x-sx,y-sy)>16){
            handler.removeCallbacks(HOLD);pending=false;dragging=true;actualButton=0;NativeInput.mouse(0,true);
        }
    }
    public static void mouse(int button,boolean down){
        if(down){
            cancelMouse();contextSent=false;
            if(menuMode&&button==0){sx=px;sy=py;pending=true;handler.postDelayed(HOLD,450);}
            else{actualButton=button;NativeInput.mouse(button,true);}
        }else{
            handler.removeCallbacks(HOLD);
            if(pending){pending=false;NativeInput.mouse(0,true);NativeInput.mouse(0,false);}
            else if(actualButton>=0){NativeInput.mouse(actualButton,false);}
            actualButton=-1;dragging=false;contextSent=false;
        }
    }
    public static void cancelMouse(){
        endAim(true);
        handler.removeCallbacks(HOLD);pending=false;dragging=false;contextSent=false;
        if(actualButton>=0){NativeInput.mouse(actualButton,false);actualButton=-1;}
    }
    private static GradientDrawable bg(int color,float radius,Context c){
        GradientDrawable d=new GradientDrawable();d.setColor(color);d.setCornerRadius(dp(c,radius));return d;
    }
    private static GradientDrawable gradient(Context c){
        GradientDrawable d=new GradientDrawable(GradientDrawable.Orientation.TL_BR,new int[]{0xff394638,0xff223128,0xff141d19});
        d.setCornerRadius(dp(c,24));d.setStroke(dp(c,1),0xff4a5946);return d;
    }
    private static boolean english(Context c){return "en".equals(prefs(c).getString("language","es"));}
    private static String tr(Context c,String es,String en){return english(c)?en:es;}
    private static String localized(Context c,String s){
        if(!english(c))return s;
        String[][] pairs={{"Inicio","Home"},{"Controles","Controls"},{"Ajustes","Settings"},{"Partidas","Saves"},{"Personalizar controles","Customize controls"},{"Actualizar detección de mando","Refresh controller detection"},{"Controles y ayuda","Controls and help"},{"Compartir registro","Share log"},{"Herramientas","Tools"},{"▶  Jugar","▶  Play"},{"Descargar","Download"},{"Importar","Import"},{"Editor táctil · Combate","Touch editor · Combat"},{"Editor táctil · Menús","Touch editor · Menus"},{"Combate / Menús","Combat / Menus"},{"Guardar","Save"},{"Cancelar","Cancel"},{"Control seleccionado","Selected control"},{"Tamaño","Size"},{"Opacidad del botón","Button opacity"},{"Opacidad global","Global opacity"},{"Visible","Visible"},{"Restaurar control","Reset control"},{"Cruceta","D-pad"},{"Guardar como base","Save as default"},{"Restaurar base","Reset to default"}};
        for(String[] p:pairs)if(p[0].equals(s))return p[1];return s;
    }
    private static TextView text(Context c,String value,float size,int color,boolean bold){
        TextView t=new TextView(c);t.setText(localized(c,value));t.setTextSize(size);t.setTextColor(color);t.setGravity(Gravity.CENTER);
        if(bold)t.setTypeface(Typeface.DEFAULT,Typeface.BOLD);return t;
    }
    private static Button button(Context c,String name,boolean main){
        Button b=new Button(c);b.setText(localized(c,name));b.setAllCaps(false);b.setTextColor(main?BG:TEXT);
        b.setBackground(bg(main?ACCENT:0xff354139,14,c));b.setMinHeight(dp(c,44));return b;
    }
    private static LinearLayout column(Context c){LinearLayout v=new LinearLayout(c);v.setOrientation(LinearLayout.VERTICAL);return v;}
    private static void add(LinearLayout l,View v,int h,int margin){
        LinearLayout.LayoutParams p=new LinearLayout.LayoutParams(-1,h<0?h:dp(l.getContext(),h));p.topMargin=dp(l.getContext(),margin);l.addView(v,p);
    }
    private static void rowButton(LinearLayout l,Button b){
        LinearLayout.LayoutParams p=new LinearLayout.LayoutParams(0,-2,1);p.setMargins(3,3,3,3);l.addView(b,p);
    }
    public static void editor(Activity a){
        a.setRequestedOrientation(ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE);
        a.getWindow().setFlags(1024,1024);
        a.getWindow().getDecorView().setSystemUiVisibility(5894);
        prepare(a);new Editor(a).show();
    }
    private static String snapshot(ControlLayout l){
        try{JSONObject j=new JSONObject();for(int i=0;i<l.items.length;i++){ControlLayout.Placement p=l.items[i];j.put(ControlLayout.DEFINITIONS[i].id,new JSONObject().put("x",p.x).put("y",p.y).put("s",p.size).put("a",p.opacity).put("v",p.visible));}return j.toString();}catch(JSONException ex){return "{}";}
    }
    private static void applySnapshot(ControlLayout l,String raw){
        try{JSONObject j=new JSONObject(raw);for(int i=0;i<l.items.length;i++){JSONObject q=j.optJSONObject(ControlLayout.DEFINITIONS[i].id);if(q==null)continue;ControlLayout.Placement p=l.items[i];p.x=clamp((float)q.optDouble("x",p.x),0,1);p.y=clamp((float)q.optDouble("y",p.y),0,1);p.size=clamp((float)q.optDouble("s",p.size),.6f,1.8f);p.opacity=clamp((float)q.optDouble("a",p.opacity),.1f,1);p.visible=q.optBoolean("v",p.visible);}}catch(JSONException ignored){}
    }
    private static final class Editor{
        final Activity a;final ControlLayout combat;ControlLayout menus;boolean editingMenu;float opacity;int selected=0;
        Preview preview;TextView title,info;SeekBar scale,local,master;CheckBox visible;boolean binding;
        Editor(Activity a){this.a=a;combat=ControlLayout.load(a);menus=readMenu(a);opacity=globalOpacity;group(combat);}
        ControlLayout layout(){return editingMenu?menus:combat;}
        void show(){
            LinearLayout root=column(a);root.setBackgroundColor(BG);root.setPadding(dp(a,10),dp(a,5),dp(a,10),dp(a,5));
            LinearLayout top=new LinearLayout(a);top.setGravity(Gravity.CENTER_VERTICAL);
            title=text(a,"Editor táctil · Combate",16,TEXT,true);top.addView(title,new LinearLayout.LayoutParams(0,-2,1));
            Button profile=button(a,"Combate / Menús",false),save=button(a,"Guardar",true),back=button(a,"Cancelar",false);
            top.addView(profile);top.addView(save);top.addView(back);add(root,top,48,0);
            LinearLayout body=new LinearLayout(a);body.setOrientation(LinearLayout.HORIZONTAL);
            preview=new Preview(a,this);body.addView(preview,new LinearLayout.LayoutParams(0,-1,1));
            ScrollView scroll=new ScrollView(a);LinearLayout panel=column(a);panel.setPadding(dp(a,8),0,dp(a,8),0);scroll.addView(panel);
            body.addView(scroll,new LinearLayout.LayoutParams(dp(a,220),-1));root.addView(body,new LinearLayout.LayoutParams(-1,0,1));
            info=text(a,"Control seleccionado",13,TEXT,true);add(panel,info,32,0);
            add(panel,text(a,"Tamaño",12,MUTED,false),20,0);scale=slider(panel,120);
            add(panel,text(a,"Opacidad del botón",12,MUTED,false),20,0);local=slider(panel,90);
            add(panel,text(a,"Opacidad global",12,MUTED,false),20,0);master=slider(panel,95);
            visible=new CheckBox(a);visible.setText(localized(a,"Visible"));visible.setTextColor(TEXT);visible.setButtonTintList(ColorStateList.valueOf(ACCENT));add(panel,visible,38,0);
            Button reset=button(a,"Restaurar control",false);add(panel,reset,40,6);
            Button base=button(a,"Guardar como base",false),restore=button(a,"Restaurar base",false);add(panel,base,42,6);add(panel,restore,42,6);
            base.setOnClickListener(v->{prefs(a).edit().putString(editingMenu?"base_menu":"base_combat",snapshot(layout())).apply();Toast.makeText(a,tr(a,"Distribución guardada como base","Layout saved as default"),Toast.LENGTH_SHORT).show();});
            restore.setOnClickListener(v->{String saved=prefs(a).getString(editingMenu?"base_menu":"base_combat","");if(saved.isEmpty()){ControlLayout fresh=editingMenu?defaultMenu():new ControlLayout();applySnapshot(layout(),snapshot(fresh));}else applySnapshot(layout(),saved);group(layout());sync();});

            scale.setOnSeekBarChangeListener(listener(0));local.setOnSeekBarChangeListener(listener(1));master.setOnSeekBarChangeListener(listener(2));
            visible.setOnCheckedChangeListener((v,on)->{if(!binding){layout().items[selected].visible=on;group(layout());preview.invalidate();}});
            profile.setOnClickListener(v->{editingMenu=!editingMenu;selected=0;title.setText(localized(a,editingMenu?"Editor táctil · Menús":"Editor táctil · Combate"));sync();});
            save.setOnClickListener(v->{group(combat);group(menus);combat.save(a);saveMenu(a,menus);globalOpacity=opacity;prefs(a).edit().putFloat("opacity",opacity).apply();a.finish();});
            back.setOnClickListener(v->a.finish());
            reset.setOnClickListener(v->{if(editingMenu){ControlLayout def=defaultMenu();ControlLayout.Placement p=def.items[selected],q=menus.items[selected];q.x=p.x;q.y=p.y;q.size=p.size;q.opacity=p.opacity;q.visible=p.visible;}else combat.reset(selected);group(layout());sync();});
            a.setContentView(root);sync();
        }
        SeekBar slider(LinearLayout p,int max){SeekBar b=new SeekBar(a);b.setMax(max);b.setProgressTintList(ColorStateList.valueOf(ACCENT));b.setThumbTintList(ColorStateList.valueOf(ACCENT));add(p,b,36,0);return b;}
        SeekBar.OnSeekBarChangeListener listener(final int kind){return new SeekBar.OnSeekBarChangeListener(){
            public void onStartTrackingTouch(SeekBar b){} public void onStopTrackingTouch(SeekBar b){}
            public void onProgressChanged(SeekBar b,int value,boolean user){if(binding||!user)return;
                ControlLayout.Placement p=layout().items[selected];
                if(kind==0)p.size=.6f+value/100f;else if(kind==1)p.opacity=.1f+value/100f;else opacity=.05f+value/100f;
                group(layout());preview.invalidate();
            }};}
        void sync(){binding=true;ControlLayout.Placement p=layout().items[selected];
            info.setText(selected==12?localized(a,"Cruceta"):ControlLayout.DEFINITIONS[selected].id.toUpperCase(Locale.ROOT));
            scale.setProgress(Math.round((p.size-.6f)*100));local.setProgress(Math.round((p.opacity-.1f)*100));master.setProgress(Math.round((opacity-.05f)*100));visible.setChecked(p.visible);
            binding=false;preview.invalidate();
        }
    }
    private static final class Preview extends View{
        final Editor e;final Paint paint=new Paint(3);final PadPainter painter=new PadPainter();RectF frame=new RectF();float lastX,lastY;boolean moving;
        Preview(Context c,Editor e){super(c);this.e=e;}
        private RectF allBounds(ControlLayout l,int i,float w,float h){
            RectF r=ModernHud.bounds(l,i,w,h);
            if(i==12){float d=r.width();r.left-=d;r.right+=d;r.bottom+=d*2;}return r;
        }
        protected void onDraw(Canvas c){
            super.onDraw(c);c.drawColor(0xff0b100c);
            float aspect=viewportW/(float)Math.max(1,viewportH), w=Math.min(getWidth(),getHeight()*aspect),h=w/aspect;
            frame.set((getWidth()-w)/2,(getHeight()-h)/2,(getWidth()+w)/2,(getHeight()+h)/2);
            c.save();c.translate(frame.left,frame.top);paint.setColor(0xff202b23);c.drawRect(0,0,w,h,paint);
            paint.setColor(0x194b7250);for(int i=1;i<10;i++)c.drawLine(w*i/10,0,w*i/10,h,paint);for(int i=1;i<6;i++)c.drawLine(0,h*i/6,w,h*i/6,paint);
            ControlLayout l=e.layout();
            for(int i=0;i<l.items.length;i++){
                if(i>=13&&i<=15||e.editingMenu&&!menuControl(i))continue;
                ControlLayout.Placement p=l.items[i];RectF r=ModernHud.bounds(l,i,w,h);
                painter.control(c,ControlLayout.DEFINITIONS[i],r,p.visible?p.opacity*e.opacity:.17f,false,0,0,true);
                if(i==e.selected){paint.setStyle(Paint.Style.STROKE);paint.setStrokeWidth(2);paint.setColor(ACCENT);c.drawRect(allBounds(l,i,w,h),paint);paint.setStyle(Paint.Style.FILL);}
            }c.restore();
        }
        public boolean onTouchEvent(MotionEvent ev){
            if(frame.width()<=0||frame.height()<=0)return true;
            float x=ev.getX()-frame.left,y=ev.getY()-frame.top,w=frame.width(),h=frame.height();ControlLayout l=e.layout();
            if(ev.getActionMasked()==MotionEvent.ACTION_DOWN){
                float best=Float.MAX_VALUE;int pick=-1;
                for(int i=0;i<l.items.length;i++){if(i>=13&&i<=15||e.editingMenu&&!menuControl(i))continue;
                    RectF r=allBounds(l,i,w,h);if(!r.contains(x,y))continue;
                    float dist=(float)Math.hypot(x-r.centerX(),y-r.centerY());if(dist<best){best=dist;pick=i;}}
                moving=pick>=0;if(moving){e.selected=pick;lastX=x;lastY=y;e.sync();}return true;
            }
            if(ev.getActionMasked()==MotionEvent.ACTION_MOVE&&moving){
                ControlLayout.Placement p=l.items[e.selected];RectF old=ModernHud.bounds(l,e.selected,w,h);
                p.x=clamp((old.centerX()+x-lastX)/w,0,1);p.y=clamp((old.centerY()+y-lastY)/h,0,1);
                RectF fitted=ModernHud.bounds(l,e.selected,w,h);p.x=fitted.centerX()/w;p.y=fitted.centerY()/h;
                lastX=x;lastY=y;invalidate();return true;
            }
            if(ev.getActionMasked()==MotionEvent.ACTION_UP||ev.getActionMasked()==MotionEvent.ACTION_CANCEL)moving=false;
            return true;
        }
    }
    // Keep original launcher actions attached; the new card only changes presentation.
    private static final class Action{final String label;final View view;Action(String l,View v){label=l;view=v;}}
    private static void collect(View v,List<Action> a){
        if(v instanceof TextView && v.isClickable() && v.hasOnClickListeners()){
            String t=((TextView)v).getText().toString().trim();if(!t.isEmpty())a.add(new Action(t,v));
        }
        if(v instanceof ViewGroup){ViewGroup g=(ViewGroup)v;for(int i=0;i<g.getChildCount();i++)collect(g.getChildAt(i),a);}
    }
    private static Action find(List<Action> a,String...names){
        for(Action x:a){String t=x.label.toLowerCase(Locale.ROOT);for(String n:names)if(t.contains(n))return x;}return null;
    }
    private static void launchEditor(Activity a){a.startActivity(new Intent().setClassName(a,"com.zerosievert.test.ControlsActivity"));}
    private static final WeakHashMap<Activity,Launcher> launchers=new WeakHashMap<>();
    public static void decorateLauncher(Activity a){
        ViewGroup content=a.findViewById(android.R.id.content);if(content==null||content.getChildCount()!=1)return;
        View old=content.getChildAt(0);if("zero-modern-launcher".equals(old.getTag()))return;
        List<Action> actions=new ArrayList<>();collect(old,actions);
        Action play=find(actions,"jugar","iniciar","play","start","abrir juego","ejecutar");
        if(play==null)return;
        Launcher l=new Launcher(a,actions,play);launchers.put(a,l);l.show(0);
    }
    private static final class Launcher{
        final Activity a;final List<Action> actions;final Action play;
        LinearLayout page,root;ScrollView scroll;
        Launcher(Activity a,List<Action> actions,Action play){this.a=a;this.actions=actions;this.play=play;}
        void addAction(String label,Action x){if(x==null)return;Button b=button(a,label,false);add(page,b,48,8);b.setOnClickListener(v->x.view.performClick());}
        void item(String label,Runnable action){Button b=button(a,label,false);add(page,b,52,8);b.setOnClickListener(v->action.run());}
        void heading(String title){add(page,text(a,title,23,TEXT,true),52,0);}
        void show(int tab){
            a.getWindow().getDecorView().setSystemUiVisibility(0);
            a.getWindow().setStatusBarColor(BG);a.getWindow().setNavigationBarColor(BG);
            if(Build.VERSION.SDK_INT>=30)a.getWindow().setDecorFitsSystemWindows(false);
            root=column(a);root.setTag("zero-modern-launcher");root.setBackgroundColor(BG);
            final int pad=dp(a,18);
            root.setPadding(pad,pad,pad,pad);
            root.setOnApplyWindowInsetsListener((view,insets)->{
                int l=insets.getSystemWindowInsetLeft(),t=insets.getSystemWindowInsetTop(),r=insets.getSystemWindowInsetRight(),b=insets.getSystemWindowInsetBottom();
                if(Build.VERSION.SDK_INT>=30){
                    android.graphics.Insets i=insets.getInsets(WindowInsets.Type.systemBars()|WindowInsets.Type.displayCutout());l=i.left;t=i.top;r=i.right;b=i.bottom;
                }
                view.setPadding(pad+l,pad+t,pad+r,pad+b);return insets;
            });
            scroll=new ScrollView(a);scroll.setFillViewport(false);page=column(a);scroll.addView(page);
            root.addView(scroll,new LinearLayout.LayoutParams(-1,0,1));
            if(tab==0)home();
            else if(tab==1)controls();
            else if(tab==2)settings();
            else logs();
            LinearLayout nav=new LinearLayout(a);nav.setGravity(Gravity.CENTER);nav.setBackground(bg(PANEL,20,a));
            String[] labels={"Inicio","Controles","Ajustes","Logs"};
            String[] icons={"⌂","⊕","⚙","≡"};
            for(int i=0;i<labels.length;i++){
                final int next=i;LinearLayout tile=column(a);tile.setGravity(Gravity.CENTER);tile.setPadding(0,dp(a,5),0,dp(a,5));tile.setBackground(bg(i==tab?0xff46523d:PANEL,14,a));
                TextView symbol=text(a,icons[i],21,i==tab?ACCENT:MUTED,true);tile.addView(symbol,new LinearLayout.LayoutParams(-1,dp(a,27)));
                TextView label=text(a,labels[i],11,i==tab?ACCENT:TEXT,false);label.setSingleLine(true);tile.addView(label,new LinearLayout.LayoutParams(-1,dp(a,20)));
                LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(0,dp(a,61),1);lp.setMargins(dp(a,2),dp(a,3),dp(a,2),dp(a,3));nav.addView(tile,lp);tile.setContentDescription(localized(a,labels[i]));tile.setOnClickListener(v->show(next));
            }
            add(root,nav,-2,8);a.setContentView(root);root.requestApplyInsets();
        }
        void home(){
            LinearLayout card=column(a);int pad=dp(a,18);card.setPadding(pad,pad,pad,pad);card.setBackground(gradient(a));add(page,card,-2,0);
            add(card,text(a,"ZERO SIEVERT",32,ACCENT,true),65,0);add(card,text(a,"Performance · 0.6.2.1",14,MUTED,false),30,0);
            String version="";try{version=a.getPackageManager().getPackageInfo(a.getPackageName(),0).versionName;}catch(Exception ignored){}
            TextView status=text(a,tr(a,"Versión de la aplicación  ","App version  ")+version,14,TEXT,false);status.setBackground(bg(0xff19241d,12,a));add(card,status,48,12);
            Button b=button(a,"▶  Jugar",true);add(card,b,64,14);b.setOnClickListener(v->play.view.performClick());
            heading(localized(a,"Herramientas"));item(localized(a,"Personalizar controles"),()->launchEditor(a));
            addAction("Actualizar detección de mando",find(actions,"detección","detect"));
            addAction("Controles y ayuda",find(actions,"ayuda","help"));
            addAction("Compartir registro",find(actions,"compartir registro","share log"));
        }
        void controls(){
            heading(tr(a,"Controles","Controls"));
            toggleSetting(tr(a,"Mira táctil absoluta","Absolute touch aim"),"absolute_touch_aim",true);
            toggleSetting(tr(a,"Entrada táctil nativa directa","Direct native touchscreen input"),"aim_native_touch",true);
            toggleSetting(tr(a,"Ratón: coordenadas del framebuffer (alternativa)","Mouse: framebuffer coordinates (alternative)"),"aim_framebuffer_coords",false);
            add(page,text(a,tr(a,"Joystick derecho y toque directo disponibles. El modo táctil original entrega pulsación, movimiento y liberación al motor (puede actuar como clic). Desactívalo para usar el ratón absoluto sin clic al apuntar. El modo MENÚ conserva sus gestos.","Right stick and direct touch are available. Original touchscreen mode forwards down, move and up to the runner (may act as a click). Disable it for absolute mouse aim without clicks. MENU retains its gestures."),12,MUTED,false),-2,6);
            toggleSetting(tr(a,"Teclado y ratón físicos (experimental)","Physical keyboard and mouse (experimental)"),"desktop_input",true);
            add(page,text(a,tr(a,"Teclas originales de PC: J = PDA · M = mapa. Se envían las teclas físicas al motor sin sustituir sus asignaciones.","Original PC keys: J = PDA · M = map. Physical keys are forwarded to the engine without replacing its bindings."),12,MUTED,false),-2,6);
            if(Build.VERSION.SDK_INT>=26){
                toggleSetting(tr(a,"Modo relativo del ratón (captura opcional)","Relative mouse mode (optional capture)"),"mouse_relative",false);
                add(page,text(a,tr(a,"En modo relativo, haz clic para capturar el ratón y pulsa Esc para liberarlo. El modo normal mantiene el puntero del sistema.","In relative mode, click to capture the mouse and press Esc to release. Normal mode retains the system pointer."),12,MUTED,false),-2,5);
                TextView sens=text(a,tr(a,"Sensibilidad del ratón relativo: ","Relative mouse sensitivity: ")+prefs(a).getInt("mouse_sensitivity",100)+"%",14,TEXT,true);
                add(page,sens,-2,5);
                SeekBar slider=new SeekBar(a);slider.setMax(275);slider.setProgress(prefs(a).getInt("mouse_sensitivity",100)-25);add(page,slider,42,4);
                slider.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener(){
                    public void onProgressChanged(SeekBar b,int p,boolean user){int value=p+25;sens.setText(tr(a,"Sensibilidad del ratón relativo: ","Relative mouse sensitivity: ")+value+"%");if(user)prefs(a).edit().putInt("mouse_sensitivity",value).apply();}
                    public void onStartTrackingTouch(SeekBar b){}
                    public void onStopTrackingTouch(SeekBar b){}
                });
            }
            CheckBox keep=new CheckBox(a);keep.setText(tr(a,"Mantener controles táctiles siempre visibles","Keep touch controls always visible"));keep.setTextColor(TEXT);keep.setButtonTintList(ColorStateList.valueOf(ACCENT));
            keep.setChecked(prefs(a).getBoolean("show_with_gamepad",false));add(page,keep,-2,8);
            keep.setOnCheckedChangeListener((v,on)->prefs(a).edit().putBoolean("show_with_gamepad",on).apply());
            add(page,text(a,tr(a,"Por defecto, toca la pantalla para mostrar los botones y usa el mando para ocultarlos. Los sticks ignoran pequeños movimientos involuntarios.","By default, touch the screen to reveal buttons and use the controller to hide them. Small stick drift is ignored."),12,MUTED,false),-2,6);

            item(tr(a,"Controles táctiles · Editor","Touch controls · Editor"),()->launchEditor(a));
            item(tr(a,"Animaciones y vibración","Animations and vibration"),()->feedbackSettings());
            addAction("Actualizar detección de mando",find(actions,"detección","detect"));
            addAction("Controles y ayuda",find(actions,"ayuda","help"));
            add(page,text(a,tr(a,"El mando Xbox virtual se mantiene activo. La configuración de un mando físico utiliza las opciones originales de la aplicación.","The virtual Xbox controller remains active. Physical controller setup uses the original app options."),13,MUTED,false),-2,14);
        }
        void settings(){
            heading(tr(a,"Configuración","Settings"));
            item(tr(a,"Partidas · Importar / exportar","Saves · Import / export"),()->saves());
            item(tr(a,"Pantalla y gráficos","Display and graphics"),()->displaySettings());
            item(tr(a,"API gráfica y compatibilidad","Graphics API and compatibility"),()->graphicsSettings());
            item(tr(a,"Rendimiento y frecuencia","Performance and refresh rate"),()->performanceSettings());
            item(tr(a,"Animaciones y vibración","Animations and vibration"),()->feedbackSettings());

            item(tr(a,"Idioma · Español / English","Language · Español / English"),()->new AlertDialog.Builder(a).setTitle(tr(a,"Idioma de la aplicación","App language")).setSingleChoiceItems(new String[]{"Español","English"},english(a)?1:0,(d,i)->{prefs(a).edit().putString("language",i==1?"en":"es").apply();d.dismiss();show(2);}).setNegativeButton(tr(a,"Cancelar","Cancel"),null).show());
            item(tr(a,"Controles táctiles","Touch controls"),()->launchEditor(a));
            item(tr(a,"Mando físico","Physical controller"),()->show(1));
        }
        void toggleSetting(String label,String key,boolean def){
            CheckBox b=new CheckBox(a);b.setText(label);b.setTextColor(TEXT);b.setButtonTintList(ColorStateList.valueOf(ACCENT));b.setChecked(prefs(a).getBoolean(key,def));add(page,b,-2,10);
            b.setOnCheckedChangeListener((v,on)->prefs(a).edit().putBoolean(key,on).apply());
        }
        void feedbackSettings(){
            show(1);page.removeAllViews();heading(tr(a,"Respuesta táctil","Touch feedback"));
            toggleSetting(tr(a,"Animaciones al pulsar","Press animations"),"press_animations",true);
            toggleSetting(tr(a,"Vibración al pulsar","Haptic feedback"),"haptics",true);
            int current=prefs(a).getInt("haptic_strength",0);
            String[] names={tr(a,"Suave","Soft"),tr(a,"Media","Medium"),tr(a,"Fuerte","Strong")};
            add(page,text(a,tr(a,"Intensidad de vibración","Haptic intensity"),16,TEXT,true),36,8);
            for(int i=0;i<names.length;i++){final int n=i;Button b=button(a,(i==current?"✓  ":"")+names[i],i==current);add(page,b,48,6);b.setOnClickListener(v->{prefs(a).edit().putInt("haptic_strength",n).apply();hapticStrength=n;haptics=prefs(a).getBoolean("haptics",true);touchFeedback(v);feedbackSettings();});}
            item(tr(a,"Volver","Back"),()->show(1));
        }
        void performanceSettings(){
            show(2);page.removeAllViews();heading(tr(a,"Rendimiento","Performance"));
            heading(tr(a,"Resolución de salida (EGL)","Output resolution (EGL)"));
            add(page,text(a,tr(a,"Limita la altura del búfer de salida sin cambiar el tamaño del HUD. No modifica directamente las superficies internas de escena, sombras o iluminación.","Limits the output buffer height without changing HUD size. Does not directly modify internal scene, shadow or lighting targets."),13,MUTED,false),-2,6);
            boolean automatic=prefs(a).getBoolean("auto_performance",false);
            int autoNow=prefs(a).getInt("auto_render_height",initialAutoHeight(a));
            Button auto=button(a,(automatic?"✓  ":"")+tr(a,"Automático · ","Automatic · ")+autoNow+"p",automatic);
            add(page,auto,52,6);
            auto.setOnClickListener(v->{prefs(a).edit().putBoolean("auto_performance",true).apply();performanceSettings();});
            add(page,text(a,tr(a,"Detecta RAM, CPU y GPU. Si el controlador expone contadores de fotogramas EGL, adapta la resolución después de caídas o periodos estables. Solo ajusta el búfer de salida; no cambia la simulación ni todos los búferes internos del motor.","Detects RAM, CPU and GPU. If the driver exposes EGL frame counters, it adapts output resolution after sustained drops or stable periods. It only adjusts the output buffer; it does not change simulation or every internal engine buffer."),12,MUTED,false),-2,6);
            int[] heights={360,540,720,900,1080,0};String[] names={tr(a,"Ultra rendimiento","Ultra performance"),tr(a,"Bajo","Low"),tr(a,"Equilibrado","Balanced"),tr(a,"Alto","High"),"Ultra",tr(a,"Original del dispositivo","Device original")};
            int current=renderHeight(a);
            for(int i=0;i<heights.length;i++){
                final int n=heights[i];boolean selected=!automatic&&n==current;
                Button b=button(a,(selected?"✓  ":"")+names[i]+(n==0?"":" · "+n+"p"),selected);
                add(page,b,48,6);
                b.setOnClickListener(v->{prefs(a).edit().putBoolean("auto_performance",false).putInt("render_height",n).apply();performanceSettings();});
            }
            toggleSetting(tr(a,"Diagnóstico de resolución EGL y OpenGL","EGL and OpenGL resolution diagnostics"),"resolution_diagnostics",false);
            add(page,text(a,tr(a,"Activa también el monitor de resolución para ver el tamaño real EGL y una muestra del viewport/FBO activo. No identifica por sí solo todas las superficies internas del motor.","Also enable the resolution monitor to see the actual EGL size and an active viewport/FBO sample. This alone does not identify every internal engine target."),12,MUTED,false),-2,5);
            heading(tr(a,"Última medición gráfica","Last graphics measurement"));
            add(page,text(a,"EGL: "+prefs(a).getString("last_game_egl_size","—")+"\nGL viewport: "+prefs(a).getString("last_game_gl_viewport","—")+"\n"+prefs(a).getString("last_game_gl_target","FBO —"),13,TEXT,false),-2,6);
            heading(tr(a,"Frecuencia de pantalla","Display refresh rate"));
            add(page,text(a,tr(a,"60 Hz recomendado para mantener el ritmo original. En algunas pantallas, 90/120 Hz aceleran el juego. La frecuencia solicitada no controla directamente la simulación.","60 Hz recommended to retain original game timing. On some displays, 90/120 Hz speed up the game. The requested refresh rate does not directly control simulation."),12,MUTED,false),-2,6);
            int[] rates={60,90,120};int selected=refreshTarget(a);
            for(int r:rates){
                Button b=button(a,(r==selected?"✓  ":"")+r+" Hz"+(r==60?tr(a," · recomendado"," · recommended"):tr(a," · experimental"," · experimental")),r==selected);
                add(page,b,42,5);
                b.setOnClickListener(v->{
                    if(r==60){prefs(a).edit().putInt("refresh_target",60).putBoolean("experimental_high_refresh",false).apply();performanceSettings();return;}
                    new AlertDialog.Builder(a).setTitle(tr(a,"Frecuencia experimental","Experimental refresh rate"))
                        .setMessage(tr(a,"Puede acelerar el movimiento, las animaciones y el tiempo del juego. Si ocurre, vuelve a 60 Hz. No es un desbloqueo de FPS independiente de la simulación.","May speed up movement, animations and game time. If this occurs, return to 60 Hz. This is not a simulation-independent FPS unlock."))
                        .setPositiveButton(tr(a,"Probar","Test"),(d,i)->{prefs(a).edit().putInt("refresh_target",r).putBoolean("experimental_high_refresh",true).apply();performanceSettings();})
                        .setNegativeButton(tr(a,"Cancelar","Cancel"),null).show();
                });
            }
            toggleSetting(tr(a,"Reducir resolución si aumenta la temperatura","Reduce resolution when hot"),"thermal_adaptive",true);
            add(page,text(a,tr(a,"Reduce inmediatamente ante calor elevado y solo recupera el límite tras 15 segundos en estado térmico normal.","Reduces immediately under high heat and restores the limit only after 15 seconds at normal thermal status."),12,MUTED,false),-2,5);
            toggleSetting(tr(a,"Mostrar FPS enviados a EGL","Show EGL submitted FPS"),"fps_monitor",false);
            add(page,text(a,tr(a,"Mide los búferes enviados por la superficie EGL, no los Hz ni los pasos de simulación. Requiere soporte del controlador.","Measures buffers submitted by the EGL surface, not display Hz or simulation steps. Requires driver support."),12,MUTED,false),-2,5);
            toggleSetting(tr(a,"Monitor de rendimiento (CPU, GL, memoria y temperatura)","Performance monitor (CPU, GL, memory and thermal)"),"performance_monitor",true);
            add(page,text(a,tr(a,"CPU del proceso y del hilo GL, espera de la cola, GC Java y memoria estimada. El tiempo real de GPU todavía no está disponible.","Process and GL-thread CPU, queue wait, Java GC and estimated memory. Actual GPU time is not available yet."),12,MUTED,false),-2,5);
            toggleSetting(tr(a,"Mostrar API gráfica activa","Show active graphics API"),"api_monitor",true);
            Button copy=button(a,tr(a,"Copiar diagnóstico del dispositivo","Copy device diagnostics"),false);
            add(page,copy,48,7);
            copy.setOnClickListener(v->{
                String report=performanceReport(a);
                android.content.ClipboardManager clipboard=(android.content.ClipboardManager)a.getSystemService(Context.CLIPBOARD_SERVICE);
                if(clipboard!=null)clipboard.setPrimaryClip(ClipData.newPlainText("ZERO Sievert diagnostics",report));
                Toast.makeText(a,tr(a,"Diagnóstico copiado al portapapeles","Diagnostics copied to clipboard"),Toast.LENGTH_LONG).show();
            });
            item(tr(a,"Volver a ajustes","Back to settings"),()->show(2));
        }
        void graphicsSettings(){
            show(2);page.removeAllViews();heading(tr(a,"API gráfica y compatibilidad","Graphics API and compatibility"));
            add(page,text(a,graphicsCapabilities(a),13,TEXT,false),-2,8);
            boolean preferAngle=false;
            try{
                android.content.pm.ApplicationInfo ai=a.getPackageManager().getApplicationInfo(a.getPackageName(),android.content.pm.PackageManager.GET_META_DATA);
                preferAngle=ai.metaData!=null&&ai.metaData.getBoolean("com.android.graphics.driver.prefer_angle",false);
            }catch(android.content.pm.PackageManager.NameNotFoundException ignored){}
            heading("ANGLE / Vulkan");
            add(page,text(a,tr(a,"Selección: automática (Android)","Selection: automatic (Android)"),13,TEXT,true),-2,5);
            add(page,text(a,Build.VERSION.SDK_INT>=37&&preferAngle?
                tr(a,"Preferencia ANGLE solicitada. Android decide según la disponibilidad del controlador, sin limitar la marca de GPU.","ANGLE preference requested. Android chooses based on driver availability, regardless of GPU brand."):
                tr(a,"Selección habitual del sistema. La preferencia ANGLE de esta APK requiere Android 17 o superior.","Normal system selection. This APK's ANGLE preference requires Android 17 or newer."),12,MUTED,false),-2,8);
            String lastRenderer=prefs(a).getString("last_game_gl_renderer","");
            String lastBackend=prefs(a).getString("last_game_gl_backend","");
            String lastVendor=prefs(a).getString("last_game_gl_vendor","");
            String lastVersion=prefs(a).getString("last_game_gl_version","");
            heading(tr(a,"Última medición dentro del juego","Last in-game measurement"));
            add(page,text(a,lastRenderer.isEmpty()?tr(a,"Sin verificar. Inicia el juego para detectar el backend real.","Unverified. Start the game to detect its actual backend."):
                lastBackend+"\nGL_RENDERER: "+lastRenderer+"\nGL_VENDOR: "+lastVendor+"\nGL_VERSION: "+lastVersion,13,TEXT,false),-2,8);
            toggleSetting(tr(a,"Mostrar API gráfica activa","Show active graphics API"),"api_monitor",true);

            add(page,text(a,tr(a,"El motor utiliza OpenGL ES. Android puede traducirlo a Vulkan mediante ANGLE cuando el sistema lo permite. Esta app no puede cambiar por sí sola el controlador del sistema.","The engine uses OpenGL ES. Android can translate it to Vulkan using ANGLE where supported. This app cannot switch the system driver itself."),13,MUTED,false),-2,12);
            item(tr(a,"Abrir opciones de desarrollador de Android","Open Android developer options"),()->{
                try{a.startActivity(new Intent(android.provider.Settings.ACTION_APPLICATION_DEVELOPMENT_SETTINGS));}
                catch(Exception e){new AlertDialog.Builder(a).setMessage(tr(a,"Activa las opciones de desarrollador desde Ajustes de Android.","Enable developer options in Android Settings.")).setPositiveButton("OK",null).show();}
            });
            if(Build.VERSION.SDK_INT>=35){
                item(tr(a,"Instrucciones de prueba ANGLE (ADB)","ANGLE test instructions (ADB)"),()->{
                    String pkg=a.getPackageName();
                    String commands="adb shell settings put global angle_gl_driver_selection_pkgs "+pkg+"\nadb shell settings put global angle_gl_driver_selection_values angle\nadb shell am force-stop "+pkg;
                    String revert="adb shell settings put global angle_gl_driver_selection_values default\nadb shell am force-stop "+pkg;
                    new AlertDialog.Builder(a).setTitle("ANGLE / Vulkan").setMessage(tr(a,"Ejecuta desde una PC con depuración USB autorizada. Estos ajustes reemplazan la lista global de selección ANGLE; conserva sus valores previos si ya los utilizas. Reinicia la app y realiza la prueba de GPU. Para volver al controlador predeterminado:\n","Run from a PC with authorized USB debugging. These settings replace the global ANGLE selection list; preserve previous values if already used. Restart the app and run the GPU test. To return to the default driver:\n")+commands+"\n\n"+revert)
                        .setPositiveButton(tr(a,"Copiar comandos ANGLE","Copy ANGLE commands"),(d,i)->copyText(a,"ANGLE",commands))
                        .setNeutralButton(tr(a,"Copiar regreso a predeterminado","Copy default restore"),(d,i)->copyText(a,"Default",revert))
                        .setNegativeButton(tr(a,"Cerrar","Close"),null).show();
                });
            }else add(page,text(a,tr(a,"La prueba ANGLE integrada en Android está documentada para Android 15 o superior.","The built-in Android ANGLE test is documented for Android 15 or newer."),12,MUTED,false),-2,8);
            item(tr(a,"Probar GPU y controlador EGL","Test GPU and EGL driver"),()->{
                final ProgressDialog progress=ProgressDialog.show(a,"GPU",tr(a,"Comprobando contexto gráfico…","Checking graphics context…"),true,false);
                new Thread(()->{
                    String report=graphicsCapabilities(a)+"\n\n"+graphicsProbe(a);
                    a.runOnUiThread(()->{if(a.isFinishing()||a.isDestroyed())return;progress.dismiss();
                        new AlertDialog.Builder(a).setTitle(tr(a,"Resultado de prueba EGL","EGL probe result")).setMessage(report+"\n\n"+tr(a,"Contexto de prueba, no medición directa del motor del juego.","Test context, not a direct measurement of the game engine.")).setPositiveButton(tr(a,"Copiar diagnóstico","Copy diagnostics"),(d,i)->copyText(a,"GPU",report)).setNegativeButton(tr(a,"Cerrar","Close"),null).show();});
                },"zs-egl-probe").start();
            });
            item(tr(a,"Modo seguro gráfico","Graphics safe mode"),()->new AlertDialog.Builder(a).setTitle(tr(a,"Restaurar ajustes gráficos","Restore graphics settings"))
                .setMessage(tr(a,"Activa resolución 540p, proporción original y frecuencia de 60 Hz. No cambia el controlador de Android ni borra partidas.","Enables 540p, original aspect ratio and 60 Hz refresh request. Does not change Android's driver or erase saves."))
                .setPositiveButton(tr(a,"Activar","Enable"),(d,i)->{prefs(a).edit().putString("screen_mode","original").putBoolean("auto_performance",false).putInt("render_height",540).putInt("refresh_target",60).putBoolean("experimental_high_refresh",false).putBoolean("thermal_adaptive",false).apply();Toast.makeText(a,tr(a,"Modo seguro guardado","Safe mode saved"),Toast.LENGTH_SHORT).show();graphicsSettings();})
                .setNegativeButton(tr(a,"Cancelar","Cancel"),null).show());
            item(tr(a,"Volver a ajustes","Back to settings"),()->show(2));
        }
        void displaySettings(){
            show(2);page.removeAllViews();heading(tr(a,"Pantalla y gráficos","Display and graphics"));
            add(page,text(a,tr(a,"El modo se aplica al entrar al juego. La resolución y el campo de visión dependen del motor.","The mode is applied when starting the game. Resolution and field of view depend on the engine."),13,MUTED,false),-2,8);
            String selected=screenMode(a);
            String[] values={"stretch","original","native"};
            String[] titles={tr(a,"Pantalla completa (recomendada)","Fullscreen (recommended)"),tr(a,"Original (16:9)","Original (16:9)"),tr(a,"Nativo (experimental)","Native (experimental)")};
            String[] detail={tr(a,"Elimina las franjas laterales estirando la imagen original. No amplía el campo de visión.","Removes side borders by stretching the original image. Does not extend the field of view."),tr(a,"Mantiene la proporción original y las franjas laterales en pantallas alargadas.","Keeps the original aspect ratio and side borders on wide displays."),tr(a,"Prueba la resolución nativa del dispositivo. En ZERO Sievert 1.4.2 el motor puede seguir limitando la imagen a 16:9.","Tests the device's native resolution. In ZERO Sievert 1.4.2 the engine may still limit the image to 16:9.")};
            for(int i=0;i<values.length;i++){
                final String mode=values[i];
                LinearLayout card=column(a);card.setPadding(dp(a,12),dp(a,8),dp(a,12),dp(a,10));card.setBackground(bg(PANEL,14,a));add(page,card,-2,10);
                Button b=button(a,(mode.equals(selected)?"✓  ":"")+titles[i],mode.equals(selected));add(card,b,48,0);
                add(card,text(a,detail[i],12,MUTED,false),-2,6);
                b.setOnClickListener(v->{prefs(a).edit().putString("screen_mode",mode).apply();displaySettings();});
            }
            item(tr(a,"Volver a ajustes","Back to settings"),()->show(2));
        }
        void logs(){
            heading("Logs");addAction("Compartir registro",find(actions,"compartir registro","share log","registro","logs"));
        }
        void saves(){
            show(2);page.removeAllViews();heading(tr(a,"Partidas guardadas","Saved games"));
            add(page,text(a,tr(a,"Archivos de guardado detectados en el almacenamiento privado del juego. Cierra la partida antes de restaurar.","Save files detected in the game's private storage. Close the running game before restoring."),13,MUTED,false),-2,4);
            item(tr(a,"+ Importar partida"," + Import save"),()->importNewSave(a));
            List<File> files=saveCandidates(a);
            if(files.isEmpty())add(page,text(a,tr(a,"No se detectaron archivos con nombres de guardado reconocibles. No se crearán ranuras ficticias.","No recognizable save files detected. No placeholder slots will be created."),14,MUTED,false),-2,14);
            for(File f:files){
                LinearLayout card=column(a);card.setPadding(dp(a,12),dp(a,10),dp(a,12),dp(a,10));card.setBackground(bg(PANEL,14,a));add(page,card,-2,10);
                TextView name=text(a,f.getName(),14,TEXT,true);name.setMaxLines(2);add(card,name,-2,0);
                add(card,text(a,android.text.format.Formatter.formatShortFileSize(a,f.length())+" · "+new java.text.SimpleDateFormat("dd/MM/yyyy HH:mm",Locale.ROOT).format(new Date(f.lastModified())),11,MUTED,false),-2,4);
                LinearLayout row=new LinearLayout(a);Button out=button(a,tr(a,"Exportar","Export"),false),in=button(a,tr(a,"Restaurar","Restore"),false);rowButton(row,out);rowButton(row,in);add(card,row,-2,4);
                out.setOnClickListener(v->pickSave(a,f,false));in.setOnClickListener(v->new AlertDialog.Builder(a).setTitle(tr(a,"Restaurar archivo","Restore file")).setMessage(tr(a,"Selecciona una copia del mismo archivo. Se conservará un respaldo local antes de reemplazarlo.","Choose a backup of the same file. A local backup will be kept before replacement.")).setPositiveButton(tr(a,"Continuar","Continue"),(d,i)->pickSave(a,f,true)).setNegativeButton(tr(a,"Cancelar","Cancel"),null).show());
            }
            item(tr(a,"Actualizar lista","Refresh list"),()->saves());
            item(tr(a,"Volver a ajustes","Back to settings"),()->show(2));
        }
    }
    private static final Pattern SAVE_NAME=Pattern.compile("(?i)(?:^|[_. -])(?:save(?:game|data)?s?|slots?|partidas?)(?:[_. -]|[0-9]|$)");
    private static List<File> saveCandidates(Activity a){
        List<File> out=new ArrayList<>();scanSave(a.getFilesDir(),out,0,false);File ext=a.getExternalFilesDir(null);if(ext!=null)scanSave(ext,out,0,false);
        Collections.sort(out,Comparator.comparing(File::getAbsolutePath));return out;
    }
    private static void scanSave(File dir,List<File> out,int depth,boolean parentSave){
        if(depth>5||out.size()>=120||dir==null)return;File[] children=dir.listFiles();if(children==null)return;
        for(File f:children){
            String n=f.getName(),lower=n.toLowerCase(Locale.ROOT);if(lower.startsWith(".")||lower.contains("backup")||lower.contains("cache")||lower.contains("log")||lower.contains("settings")||lower.contains("config")||lower.contains("control")||lower.equals("game.droid"))continue;
            boolean match=SAVE_NAME.matcher(n).find()||lower.endsWith(".sav")||lower.endsWith(".save");
            if(f.isDirectory())scanSave(f,out,depth+1,parentSave||match);
            else if(f.isFile()&&f.length()>0&&(match||parentSave)&&!lower.endsWith(".apk")&&!lower.endsWith(".so")&&!lower.endsWith(".zip"))out.add(f);
        }
    }
    // Native PC-format slot filenames are save_shared_1.dat through save_shared_3.dat.
    // Only offer directories with evidence of an initialized save system; never guess
    // an Android destination or write into another application's storage.
    private static final Pattern SHARED_SAVE=Pattern.compile("(?i)save_shared_[1-3]\\.dat");
    private static final Pattern IMPORT_NAME=Pattern.compile("(?i)(?:backup_[0-9]+_)?save_shared_[1-3]\\.dat");
    private static void findSlotDirs(File root,File dir,Set<File> out,int depth) throws IOException{
        if(dir==null||depth>5||out.size()>=30)return;
        File canonical=dir.getCanonicalFile();
        if(!canonical.equals(dir.getAbsoluteFile()))return;
        String base=root.getCanonicalPath();
        if(!canonical.getPath().equals(base)&&!canonical.getPath().startsWith(base+File.separator))return;
        File[] children=dir.listFiles();if(children==null)return;
        for(File f:children){
            String n=f.getName().toLowerCase(Locale.ROOT);
            if(f.isFile()&&(SHARED_SAVE.matcher(n).matches()||n.equals("settings_shared.json"))){out.add(canonical);break;}
        }
        for(File f:children){
            String n=f.getName().toLowerCase(Locale.ROOT);
            if(f.isDirectory()&&!n.startsWith(".")&&!n.contains("backup")&&!n.contains("cache")&&!n.contains("log")&&!n.equals("gamedata")&&!n.equals("mods"))
                findSlotDirs(root,f,out,depth+1);
        }
    }
    private static List<File> slotDirs(Activity a)throws IOException{
        Set<File> dirs=new LinkedHashSet<>();
        File root=a.getFilesDir().getCanonicalFile();findSlotDirs(root,root,dirs,0);
        File external=a.getExternalFilesDir(null);
        if(external!=null){root=external.getCanonicalFile();findSlotDirs(root,root,dirs,0);}
        List<File> list=new ArrayList<>(dirs);Collections.sort(list,Comparator.comparing(File::getAbsolutePath));return list;
    }
    private static void importNewSave(Activity a){
        try{
            List<File> dirs=slotDirs(a);
            if(dirs.isEmpty()){
                new AlertDialog.Builder(a).setTitle(tr(a,"Inicializar almacenamiento del juego","Initialize game storage"))
                    .setMessage(tr(a,"Abre ZERO Sievert hasta el menú principal y sal del juego. Vuelve a Partidas. Si todavía no se detecta su carpeta, crea una partida de prueba y vuelve a intentarlo.","Open ZERO Sievert to the main menu and exit. Return to Saves. If its folder is still not detected, create a test save and try again."))
                    .setPositiveButton("OK",null).show();return;
            }
            if(dirs.size()==1){selectSlot(a,dirs.get(0));return;}
            String[] paths=new String[dirs.size()];for(int i=0;i<paths.length;i++)paths[i]=dirs.get(i).getAbsolutePath();
            new AlertDialog.Builder(a).setTitle(tr(a,"Carpeta de guardado detectada","Detected save folder")).setItems(paths,(d,i)->selectSlot(a,dirs.get(i))).setNegativeButton(tr(a,"Cancelar","Cancel"),null).show();
        }catch(IOException ex){new AlertDialog.Builder(a).setMessage(ex.getMessage()).setPositiveButton("OK",null).show();}
    }
    private static void selectSlot(Activity a,File dir){
        String[] slots=new String[3];
        for(int i=1;i<=3;i++){File f=new File(dir,"save_shared_"+i+".dat");slots[i-1]=tr(a,"Ranura ","Slot ")+i+" · "+(f.exists()?tr(a,"Ocupada","Occupied"):tr(a,"Vacía","Empty"));}
        new AlertDialog.Builder(a).setTitle(tr(a,"Importar a una ranura","Import to slot")).setItems(slots,(d,i)->{
            File target=new File(dir,"save_shared_"+(i+1)+".dat");
            if(target.exists())new AlertDialog.Builder(a).setTitle(tr(a,"Reemplazar partida","Replace save")).setMessage(tr(a,"Se guardará una copia de seguridad de la partida actual. Cierra el juego antes de continuar.","The current save will be backed up. Close the game before continuing.")).setPositiveButton(tr(a,"Continuar","Continue"),(dialog,k)->pickNewSave(a,target)).setNegativeButton(tr(a,"Cancelar","Cancel"),null).show();
            else pickNewSave(a,target);
        }).setNegativeButton(tr(a,"Cancelar","Cancel"),null).show();
    }
    private static final int NEW_SAVE=27103;
    private static void pickNewSave(Activity a,File f){
        prefs(a).edit().putString("pending_save",f.getAbsolutePath()).apply();
        Intent i=new Intent(Intent.ACTION_OPEN_DOCUMENT);i.addCategory(Intent.CATEGORY_OPENABLE);i.setType("*/*");
        try{a.startActivityForResult(i,NEW_SAVE);}catch(Exception e){Toast.makeText(a,e.getMessage(),Toast.LENGTH_LONG).show();}
    }
    private static String documentName(Activity a,Uri uri){
        try(android.database.Cursor c=a.getContentResolver().query(uri,new String[]{android.provider.OpenableColumns.DISPLAY_NAME},null,null,null)){
            if(c!=null&&c.moveToFirst())return c.getString(0);
        }catch(Exception ignored){}
        return "";
    }
    private static boolean validNewTarget(Activity a,File target)throws IOException{
        if(!SHARED_SAVE.matcher(target.getName()).matches()||!target.getCanonicalFile().equals(target.getAbsoluteFile()))return false;
        for(File dir:slotDirs(a))if(dir.equals(target.getCanonicalFile().getParentFile()))return true;
        return false;
    }
    private static final int EXPORT_SAVE=27101,IMPORT_SAVE=27102;
    private static void pickSave(Activity a,File f,boolean restore){
        prefs(a).edit().putString("pending_save",f.getAbsolutePath()).apply();
        Intent i=new Intent(restore?Intent.ACTION_OPEN_DOCUMENT:Intent.ACTION_CREATE_DOCUMENT);
        i.addCategory(Intent.CATEGORY_OPENABLE);i.setType("application/octet-stream");
        if(!restore)i.putExtra(Intent.EXTRA_TITLE,f.getName());
        try{a.startActivityForResult(i,restore?IMPORT_SAVE:EXPORT_SAVE);}catch(Exception ex){Toast.makeText(a,ex.getMessage(),Toast.LENGTH_LONG).show();}
    }
    private static void transfer(InputStream in,OutputStream out,long max) throws IOException{
        byte[] b=new byte[65536];long total=0;int n;while((n=in.read(b))!=-1){total+=n;if(total>max)throw new IOException("Save exceeds size limit");out.write(b,0,n);}
    }
    public static void activityResult(Activity a,int request,int result,Intent data){
        if(request!=EXPORT_SAVE&&request!=IMPORT_SAVE&&request!=NEW_SAVE)return;
        String path=prefs(a).getString("pending_save","");prefs(a).edit().remove("pending_save").apply();
        if(result!=Activity.RESULT_OK||data==null||data.getData()==null)return;
        File target=new File(path);boolean found=false;
        try{for(File f:saveCandidates(a))if(f.getCanonicalFile().equals(target.getCanonicalFile())){found=true;break;}
            if(request==NEW_SAVE)found=validNewTarget(a,target);
            if(!found)throw new IOException("Save path no longer recognized");
            Uri uri=data.getData();
            if(request==NEW_SAVE&&!IMPORT_NAME.matcher(documentName(a,uri)).matches())throw new IOException(tr(a,"Selecciona un archivo save_shared_1.dat, save_shared_2.dat o save_shared_3.dat (o su copia backup).","Select a save_shared_1.dat, save_shared_2.dat or save_shared_3.dat file (or its backup)."));
            if(request==EXPORT_SAVE){
                try(InputStream in=new FileInputStream(target);OutputStream out=a.getContentResolver().openOutputStream(uri,"w")){if(out==null)throw new IOException("Cannot open destination");transfer(in,out,256L*1024*1024);}
            }else{
                File temp=File.createTempFile("restore_",".tmp",target.getParentFile());
                try{
                    try(InputStream in=a.getContentResolver().openInputStream(uri);OutputStream out=new FileOutputStream(temp)){if(in==null)throw new IOException("Cannot open source");transfer(in,out,256L*1024*1024);}
                    if(temp.length()==0)throw new IOException("Empty save");
                    if(target.exists()){
                    File backupDir=new File(a.getFilesDir(),"zero-save-backups");if(!backupDir.isDirectory()&&!backupDir.mkdirs())throw new IOException("Cannot create backup");
                    File backup=new File(backupDir,System.currentTimeMillis()+"_"+target.getName());
                    try(InputStream in=new FileInputStream(target);OutputStream out=new FileOutputStream(backup)){transfer(in,out,256L*1024*1024);}
                    }
                    android.system.Os.rename(temp.getAbsolutePath(),target.getAbsolutePath());
                }finally{temp.delete();}
            }
            Toast.makeText(a,request==EXPORT_SAVE?tr(a,"Exportación completada","Export completed"):request==NEW_SAVE?tr(a,"Importación completada","Import completed"):tr(a,"Restauración completada","Restore completed"),Toast.LENGTH_LONG).show();
        }catch(Exception ex){new AlertDialog.Builder(a).setTitle(tr(a,"Error de archivo","File error")).setMessage(String.valueOf(ex.getMessage())).setPositiveButton("OK",null).show();}
        Launcher l=launchers.get(a);if(l!=null)l.saves();
    }
}

