package com.zerosievert.test;
import android.app.Activity;
import android.graphics.*;
import android.view.*;
import android.widget.FrameLayout;
import java.util.*;
/** Each finger keeps its action until release/cancel, independent of other fingers. */
public final class TouchOverlay extends View {
    private static TouchOverlay instance;
    private final Activity activity;
    private final Paint paint=new Paint(Paint.ANTI_ALIAS_FLAG);
    private final ArrayList<Control> controls=new ArrayList<Control>();
    private final HashMap<Integer,Contact> pointers=new HashMap<Integer,Contact>();
    private final HashSet<Integer> pressedKeys=new HashSet<Integer>();
    private final boolean[] mouseDown=new boolean[2];
    private boolean gameMode,rightNext,inventoryHint,editing;
    private int selected=Integer.MIN_VALUE,editPointer=-1;
    private float dragX,dragY,aimX,aimY,aimRadius,aimKnobX,aimKnobY;
    private boolean analogAim;
    private static final int SETTINGS=-23,EDIT=-24,PLUS=-25,MINUS=-26,RESET=-27,DONE=-28;
    private float stickX,stickY,stickRadius,knobX,knobY;
    private int aimPointer=-1,stickPointer=-1,menuPointer=-1;
    private View gameSurface;
    private final int[] ours=new int[2],theirs=new int[2];
    private int controlColor;private float aimSensitivity;
    private static final int STICK=-10,AIM=-11,MENU=-12,MODE=-20,RIGHT_NEXT=-21,LOG=-22,FIRE=-30,SCOPE=-31;
    private static final class Control{String label;RectF bounds;int action;Control(String l,RectF b,int a){label=l;bounds=b;action=a;}}
    private static final class Contact{int action,mouseButton;Contact(int a){action=a;}}
    public static void install(Activity activity){
        Diagnostics.start(activity);Settings.applyDisplay(activity);ViewGroup content=activity.findViewById(android.R.id.content);if(content==null)return;
        TouchOverlay overlay=new TouchOverlay(activity);overlay.gameSurface=findSurface(content);
        content.addView(overlay,new FrameLayout.LayoutParams(-1,-1));instance=overlay;
    }
    public static void pause(){if(instance!=null)instance.releaseAll();}
    private final Runnable flush=new Runnable(){public void run(){if(isAttachedToWindow()){if(hasWindowFocus())NativeInput.flushPending();postDelayed(this,120);}}};
    protected void onAttachedToWindow(){super.onAttachedToWindow();post(flush);}
    private String profile(int action){return (gameMode?"game_":"menu_")+action;}
    private RectF geometry(int action,RectF base){
        android.content.SharedPreferences p=Settings.prefs(activity);String k=profile(action);
        float w=getWidth(),h=getHeight(),scale=p.getFloat(k+"_scale",1f);
        float cx=p.getFloat(k+"_x",base.centerX()/w)*w,cy=p.getFloat(k+"_y",base.centerY()/h)*h;
        float hw=Math.min(w/2,base.width()*scale/2),hh=Math.min(h/2,base.height()*scale/2);
        cx=Math.max(hw,Math.min(w-hw,cx));cy=Math.max(hh,Math.min(h-hh,cy));return new RectF(cx-hw,cy-hh,cx+hw,cy+hh);
    }
    private boolean editable(int action){return action!=EDIT&&action!=SETTINGS&&action!=MODE&&action!=PLUS&&action!=MINUS&&action!=RESET&&action!=DONE;}
    private void savePosition(int action,float x,float y){String k=profile(action);Settings.prefs(activity).edit().putFloat(k+"_x",x/getWidth()).putFloat(k+"_y",y/getHeight()).apply();}
    private void resizeSelected(float factor){if(selected==Integer.MIN_VALUE)return;String k=profile(selected)+"_scale";android.content.SharedPreferences p=Settings.prefs(activity);p.edit().putFloat(k,Math.max(.55f,Math.min(1.8f,p.getFloat(k,1f)*factor))).apply();layoutControls();invalidate();}
    private void resetLayout(){android.content.SharedPreferences p=Settings.prefs(activity);android.content.SharedPreferences.Editor e=p.edit();String prefix=gameMode?"game_":"menu_";for(String k:p.getAll().keySet())if(k.startsWith(prefix))e.remove(k);e.apply();selected=Integer.MIN_VALUE;layoutControls();invalidate();}
    private void switchMode(boolean mode){releaseAll();gameMode=mode;rightNext=false;layoutControls();invalidate();}
    private void autoMode(int key){if(!Settings.automatic(activity))return;if(key==KeyEvent.KEYCODE_TAB){if(gameMode){inventoryHint=true;switchMode(false);}else if(inventoryHint){inventoryHint=false;switchMode(true);}}else if(key==KeyEvent.KEYCODE_ESCAPE&&inventoryHint){inventoryHint=false;switchMode(true);}}

    private static View findSurface(View view){
        if(view instanceof android.opengl.GLSurfaceView)return view;
        if(view instanceof ViewGroup){ViewGroup group=(ViewGroup)view;for(int i=0;i<group.getChildCount();i++){View result=findSurface(group.getChildAt(i));if(result!=null)return result;}}
        return null;
    }
    private TouchOverlay(Activity a){super(a);activity=a;setFocusable(false);setClickable(true);setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);paint.setTypeface(Typeface.create("sans-serif-medium",Typeface.NORMAL));}
    private void add(String label,float x,float y,float w,float h,int action){RectF base=new RectF(x,y,x+w,y+h);controls.add(new Control(label,editable(action)?geometry(action,base):base,action));}
    protected void onSizeChanged(int w,int h,int oldW,int oldH){releaseAll();layoutControls();}
    private void layoutControls(){
        controls.clear();controlColor=((Settings.opacity(activity)*255/100)<<24)|0x202a30;aimSensitivity=Settings.sensitivity(activity);float w=getWidth(),h=getHeight(),s=Math.min(h/440f,w/940f),b=49*s,gap=7*s;if(w==0||h==0)return;
        add(gameMode?"JUEGO":"MENÚ",w/2-70*s,8*s,140*s,43*s,MODE);
        add("Esc",w-2*b-2*gap,8*s,b,b,KeyEvent.KEYCODE_ESCAPE);add("Enter",w-b-gap,8*s,b,b,KeyEvent.KEYCODE_ENTER);
        add("Tab",gap,8*s,b,b,KeyEvent.KEYCODE_TAB);add("Editar",w*.25f,8*s,72*s,43*s,EDIT);add("Ajustes",w*.62f,8*s,78*s,43*s,SETTINGS);add("Registro",gap,h-36*s,83*s,30*s,LOG);
        if(!gameMode){add(rightNext?"Der. ✓":"Der.",w-3*b-3*gap,8*s,b,b,RIGHT_NEXT);editorBar(w,h,s);return;}
        RectF stick=geometry(STICK,new RectF(w*.14f-76*s,h*.73f-76*s,w*.14f+76*s,h*.73f+76*s));stickX=stick.centerX();stickY=stick.centerY();stickRadius=Math.min(stick.width(),stick.height())/2;knobX=stickX;knobY=stickY;
        analogAim=Settings.twin(activity);RectF aim=geometry(AIM,new RectF(w*.73f-67*s,h*.51f-67*s,w*.73f+67*s,h*.51f+67*s));aimX=aim.centerX();aimY=aim.centerY();aimRadius=Math.min(aim.width(),aim.height())/2;aimKnobX=aimX;aimKnobY=aimY;
        add("Disparo",w-93*s,h-112*s,80*s,80*s,FIRE);add("Mira",w-93*s,h-197*s,72*s,66*s,SCOPE);
        add("R",w-154*s,h-88*s,b,b,KeyEvent.KEYCODE_R);add("F",w-154*s,h-148*s,b,b,KeyEvent.KEYCODE_F);add("E",w-213*s,h-88*s,b,b,KeyEvent.KEYCODE_E);
        add("Shift",w*.27f,h-99*s,63*s,b,KeyEvent.KEYCODE_SHIFT_LEFT);
        String[] labels={"1","2","3","4","G","J","L","N"};
        int[] keys={KeyEvent.KEYCODE_1,KeyEvent.KEYCODE_2,KeyEvent.KEYCODE_3,KeyEvent.KEYCODE_4,KeyEvent.KEYCODE_G,KeyEvent.KEYCODE_J,KeyEvent.KEYCODE_L,KeyEvent.KEYCODE_N};
        float rowWidth=8*(b+gap)-gap;for(int i=0;i<labels.length;i++)add(labels[i],w*.5f-rowWidth/2+i*(b+gap),h-b-7*s,b,b,keys[i]);
        editorBar(w,h,s);
    }
    private void editorBar(float w,float h,float s){if(!editing)return;float y=60*s;add("-",w*.30f,y,48*s,42*s,MINUS);add("+",w*.36f,y,48*s,42*s,PLUS);add("Restaurar",w*.42f,y,100*s,42*s,RESET);add("Listo",w*.54f,y,75*s,42*s,DONE);}
    protected void onDraw(Canvas canvas){
        super.onDraw(canvas);float s=Math.min(getHeight()/440f,getWidth()/940f);
        if(gameMode){paint.setColor(0x66202a30);paint.setStyle(Paint.Style.FILL);canvas.drawCircle(stickX,stickY,stickRadius,paint);
            paint.setColor(0xaab7c4c9);paint.setStyle(Paint.Style.STROKE);paint.setStrokeWidth(2*s);canvas.drawCircle(stickX,stickY,stickRadius,paint);
            paint.setStyle(Paint.Style.FILL);paint.setColor(0xbbaaadaf);canvas.drawCircle(knobX,knobY,stickRadius*.36f,paint);}
        if(gameMode&&analogAim){paint.setStyle(Paint.Style.FILL);paint.setColor(0x66202a30);canvas.drawCircle(aimX,aimY,aimRadius,paint);paint.setStyle(Paint.Style.STROKE);paint.setColor(editing&&selected==AIM?0xffffc044:0xaab7c4c9);paint.setStrokeWidth(2*s);canvas.drawCircle(aimX,aimY,aimRadius,paint);paint.setStyle(Paint.Style.FILL);paint.setColor(0xbbaaadaf);canvas.drawCircle(aimKnobX,aimKnobY,aimRadius*.36f,paint);}
        if(editing&&selected==STICK&&gameMode){paint.setStyle(Paint.Style.STROKE);paint.setColor(0xffffc044);paint.setStrokeWidth(3*s);canvas.drawCircle(stickX,stickY,stickRadius,paint);paint.setStyle(Paint.Style.FILL);}
        for(Control c:controls){
            boolean active=(c.action>=0&&pressedKeys.contains(c.action))||(c.action==FIRE&&mouseDown[0])||(c.action==SCOPE&&mouseDown[1])||(c.action==RIGHT_NEXT&&rightNext);
            paint.setStyle(Paint.Style.FILL);paint.setColor(active?0xc2976131:controlColor);canvas.drawRoundRect(c.bounds,9*s,9*s,paint);
            paint.setStyle(Paint.Style.STROKE);paint.setStrokeWidth(1.3f*s);paint.setColor(editing&&selected==c.action?0xffffc044:0xbbaabbc2);canvas.drawRoundRect(c.bounds,9*s,9*s,paint);
            paint.setStyle(Paint.Style.FILL);paint.setColor(0xeeffffff);paint.setTextSize(14*s);paint.setTextAlign(Paint.Align.CENTER);
            canvas.drawText(c.label,c.bounds.centerX(),c.bounds.centerY()-(paint.ascent()+paint.descent())/2,paint);
        }
    }
    public boolean onTouchEvent(MotionEvent event){
        int action=event.getActionMasked(),index=event.getActionIndex();
        if(editing)return editTouch(event);
        if(action==MotionEvent.ACTION_DOWN||action==MotionEvent.ACTION_POINTER_DOWN){
            int id=event.getPointerId(index);float x=event.getX(index),y=event.getY(index);
            if(action==MotionEvent.ACTION_DOWN)getParent().requestDisallowInterceptTouchEvent(true);
            for(int i=controls.size()-1;i>=0;i--){Control c=controls.get(i);if(c.bounds.contains(x,y)){
                if(c.action==MODE){inventoryHint=false;switchMode(!gameMode);}
                else if(c.action==EDIT){releaseAll();editing=true;selected=Integer.MIN_VALUE;layoutControls();}
                else if(c.action==SETTINGS){releaseAll();Settings.show(activity,()->{layoutControls();invalidate();});}
                else if(c.action==RIGHT_NEXT){rightNext=!rightNext;layoutControls();}
                else if(c.action==LOG){releaseAll();Diagnostics.share(activity);}
                else if(NativeInput.ready()){pointers.put(id,new Contact(c.action));syncButtons();}
                invalidate();return true;
            }}
            if(!NativeInput.ready())return true;
            if(gameMode&&stickPointer==-1&&Math.hypot(x-stickX,y-stickY)<=stickRadius*1.25f){stickPointer=id;pointers.put(id,new Contact(STICK));updateStick(x,y);}
            else if(gameMode&&aimPointer==-1){aimPointer=id;Contact c=new Contact(AIM);c.mouseButton=analogAim&&Math.hypot(x-aimX,y-aimY)<=aimRadius*1.25f?1:0;pointers.put(id,c);if(c.mouseButton==1)updateAim(x,y);else movePointer(x,y);}
            else if(!gameMode&&menuPointer==-1){menuPointer=id;Contact c=new Contact(MENU);c.mouseButton=rightNext?1:0;pointers.put(id,c);movePointer(x,y);syncButtons();rightNext=false;layoutControls();}
        }else if(action==MotionEvent.ACTION_MOVE){
            for(int i=0;i<event.getPointerCount();i++){Contact c=pointers.get(event.getPointerId(i));if(c==null)continue;if(c.action==STICK)updateStick(event.getX(i),event.getY(i));else if(c.action==AIM&&c.mouseButton==1)updateAim(event.getX(i),event.getY(i));else if(c.action==AIM||c.action==MENU)movePointer(event.getX(i),event.getY(i));}
        }else if(action==MotionEvent.ACTION_UP||action==MotionEvent.ACTION_POINTER_UP){
            int id=event.getPointerId(index);Contact c=pointers.remove(id);
            if(c!=null){if(c.action==STICK){stickPointer=-1;updateStick(stickX,stickY);}if(c.action==AIM){aimPointer=-1;aimKnobX=aimX;aimKnobY=aimY;}if(c.action==MENU){movePointer(event.getX(index),event.getY(index));menuPointer=-1;}syncButtons();if(c.action>=0)autoMode(c.action);}
            if(action==MotionEvent.ACTION_UP)performClick();
        }else if(action==MotionEvent.ACTION_CANCEL)releaseAll();
        invalidate();return true;
    }
    public boolean performClick(){super.performClick();return true;}
    private boolean editTouch(MotionEvent e){int action=e.getActionMasked();int i=e.getActionIndex();float x=e.getX(i),y=e.getY(i);
        if(action==MotionEvent.ACTION_DOWN){editPointer=e.getPointerId(i);int hit=Integer.MIN_VALUE;float cx=0,cy=0;
            for(int j=controls.size()-1;j>=0;j--){Control c=controls.get(j);if(!c.bounds.contains(x,y))continue;
                if(c.action==DONE||c.action==EDIT){editing=false;selected=Integer.MIN_VALUE;layoutControls();invalidate();return true;}
                if(c.action==PLUS){editPointer=-1;resizeSelected(1.12f);return true;}if(c.action==MINUS){editPointer=-1;resizeSelected(1/1.12f);return true;}if(c.action==RESET){resetLayout();return true;}
                if(c.action==MODE){gameMode=!gameMode;selected=Integer.MIN_VALUE;layoutControls();invalidate();return true;}
                if(editable(c.action)){hit=c.action;cx=c.bounds.centerX();cy=c.bounds.centerY();}break;
            }
            if(hit==Integer.MIN_VALUE&&gameMode&&Math.hypot(x-stickX,y-stickY)<=stickRadius){hit=STICK;cx=stickX;cy=stickY;}
            if(hit==Integer.MIN_VALUE&&gameMode&&analogAim&&Math.hypot(x-aimX,y-aimY)<=aimRadius){hit=AIM;cx=aimX;cy=aimY;}
            selected=hit;dragX=x-cx;dragY=y-cy;invalidate();
        }else if(action==MotionEvent.ACTION_MOVE&&selected!=Integer.MIN_VALUE&&editPointer>=0){int idx=e.findPointerIndex(editPointer);if(idx>=0){savePosition(selected,e.getX(idx)-dragX,e.getY(idx)-dragY);layoutControls();invalidate();}}
        else if(action==MotionEvent.ACTION_UP||action==MotionEvent.ACTION_CANCEL){editPointer=-1;}
        return true;
    }
    private void updateAim(float x,float y){float dx=x-aimX,dy=y-aimY,len=(float)Math.hypot(dx,dy);if(len<aimRadius*.10f){aimKnobX=aimX;aimKnobY=aimY;return;}float limit=Math.max(1,aimRadius);if(len>limit){dx*=limit/len;dy*=limit/len;}aimKnobX=aimX+dx;aimKnobY=aimY+dy;float range=Math.min(getWidth(),getHeight())*.65f*aimSensitivity;movePointer(getWidth()/2f+dx/limit*range,getHeight()/2f+dy/limit*range);}
    private void movePointer(float x,float y){
        if(gameSurface==null)gameSurface=findSurface(activity.findViewById(android.R.id.content));
        if(gameSurface!=null){getLocationOnScreen(ours);gameSurface.getLocationOnScreen(theirs);
            x+=ours[0]-theirs[0];y+=ours[1]-theirs[1];x=Math.max(0,Math.min(gameSurface.getWidth()-1,x));y=Math.max(0,Math.min(gameSurface.getHeight()-1,y));}
        NativeInput.move(x,y);
    }
    private void updateStick(float x,float y){
        float dx=x-stickX,dy=y-stickY,len=(float)Math.hypot(dx,dy),limit=Math.max(stickRadius,1);if(len>limit){dx*=limit/len;dy*=limit/len;}
        knobX=stickX+dx;knobY=stickY+dy;float dead=stickRadius*.12f;
        key(KeyEvent.KEYCODE_A,dx< -dead);key(KeyEvent.KEYCODE_D,dx>dead);key(KeyEvent.KEYCODE_W,dy< -dead);key(KeyEvent.KEYCODE_S,dy>dead);
    }
    private void key(int code,boolean down){if(down&&pressedKeys.add(code))NativeInput.key(code,true);else if(!down&&pressedKeys.remove(code))NativeInput.key(code,false);}
    private void syncButtons(){
        HashSet<Integer> desired=new HashSet<Integer>();boolean[] mouse=new boolean[2];
        for(Contact c:pointers.values()){if(c.action>=0)desired.add(c.action);else if(c.action==FIRE)mouse[0]=true;else if(c.action==SCOPE)mouse[1]=true;else if(c.action==MENU)mouse[c.mouseButton]=true;}
        for(int code:new HashSet<Integer>(pressedKeys)){if(code==KeyEvent.KEYCODE_W||code==KeyEvent.KEYCODE_A||code==KeyEvent.KEYCODE_S||code==KeyEvent.KEYCODE_D)continue;if(!desired.contains(code))key(code,false);}
        for(int code:desired)key(code,true);for(int i=0;i<2;i++)if(mouse[i]!=mouseDown[i]){mouseDown[i]=mouse[i];NativeInput.mouse(i,mouse[i]);}
    }
    private void releaseAll(){
        for(int code:new HashSet<Integer>(pressedKeys))key(code,false);for(int i=0;i<2;i++)if(mouseDown[i]){NativeInput.mouse(i,false);mouseDown[i]=false;}
        pointers.clear();aimPointer=stickPointer=menuPointer=-1;knobX=stickX;knobY=stickY;aimKnobX=aimX;aimKnobY=aimY;invalidate();
    }
    public void onWindowFocusChanged(boolean focus){super.onWindowFocusChanged(focus);if(!focus)releaseAll();}
    protected void onDetachedFromWindow(){removeCallbacks(flush);releaseAll();if(instance==this)instance=null;super.onDetachedFromWindow();}
}
