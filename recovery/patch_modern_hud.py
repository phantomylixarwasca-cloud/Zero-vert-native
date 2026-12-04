#!/usr/bin/env python3
"""Compile the native UI helper and patch the existing touch and launcher entrypoints."""
import os,re,sys,subprocess,zipfile,shutil
from pathlib import Path
decoded=Path(sys.argv[1])
root=decoded/'smali_classes2/com/zerosievert/test'
here=Path(__file__).parent
work=Path('modern-hud-build')
work.mkdir(exist_ok=True)
sdk=Path(os.environ['ANDROID_HOME'])
androids=sorted(sdk.glob('platforms/android-*/android.jar'),key=lambda p:int(re.search(r'android-(\d+)',str(p))[1]) if re.search(r'android-(\d+)',str(p)) else 0)
if not androids:
    subprocess.run(['sdkmanager','platforms;android-35'],check=True)
    androids=[sdk/'platforms/android-35/android.jar']
android=androids[-1]
# The declarations below are compile-only. Runtime uses the actual recovered classes.
stub=work/'stubsrc'
stub.mkdir(exist_ok=True)
(stub/'ControlLayout.java').write_text('''package com.zerosievert.test;
import android.content.Context; import android.graphics.RectF;
public final class ControlLayout {
 public static final Definition[] DEFINITIONS=null; public final Placement[] items=null;
 public static class Definition { public String id; }
 public static class Placement { public float x,y,size,opacity; public boolean visible; }
 public ControlLayout(){}
 public static ControlLayout load(Context c){return null;} public void save(Context c){} public void reset(int i){}
 public RectF rawBounds(int i,float w,float h){return null;}
}''')
(stub/'PadPainter.java').write_text('''package com.zerosievert.test;
import android.graphics.Canvas;import android.graphics.RectF;
public final class PadPainter {public PadPainter(){} public void control(Canvas c,ControlLayout.Definition d,RectF r,float a,boolean b,float x,float y,boolean e){}}
''')
(stub/'ControllerBridge.java').write_text('''package com.zerosievert.test;
public final class ControllerBridge {public static void button(int key,boolean down){}}
''')
(stub/'TouchOverlay.java').write_text('''package com.zerosievert.test;
import android.content.Context; import android.view.View;
public final class TouchOverlay extends View {public TouchOverlay(Context c){super(c);} public void releaseAll(){}}
''')
(stub/'NativeInput.java').write_text('''package com.zerosievert.test;
final class NativeInput {static void move(float x,float y){} static void mouse(int b,boolean d){} static void key(int k,boolean d){} static boolean ready(){return false;}}
''')
stubs=work/'stubs'
classes=work/'classes'
dex=work/'dex'
for p in (stubs,classes,dex):p.mkdir(exist_ok=True)
subprocess.run(['javac','-source','8','-target','8','-cp',str(android),'-d',str(stubs),*map(str,stub.glob('*.java'))],check=True)
subprocess.run(['javac','-source','8','-target','8','-cp',str(android)+os.pathsep+str(stubs),'-d',str(classes),str(here/'ModernHud.java')],check=True)
subprocess.run([str(sdk/'build-tools/35.0.0/d8'),'--min-api','24','--lib',str(android),'--classpath',str(stubs),'--output',str(dex),*map(str,classes.rglob('*.class'))],check=True)
# Decode a minimal temporary APK to obtain smali, then merge only our generated classes.
mini=work/'helper.apk'
with zipfile.ZipFile('reference.apk') as original, zipfile.ZipFile(mini,'w') as z:
    z.writestr('AndroidManifest.xml',original.read('AndroidManifest.xml'))
    z.write(dex/'classes.dex','classes.dex')
subprocess.run(['java','-jar','apktool.jar','d','-r','-f','-o',str(work/'decoded'),str(mini)],check=True)
generated=list((work/'decoded'/'smali'/'com'/'zerosievert'/'test').glob('ModernHud*.smali'))
assert generated,'ModernHud compilation produced no smali'
for p in generated:shutil.copyfile(p,root/p.name)
# Use one source of geometry for runtime and editor.
p=root/'ControlLayout.smali';s=p.read_text()
s=s.replace('.method private rawBounds(IFF)Landroid/graphics/RectF;','.method public rawBounds(IFF)Landroid/graphics/RectF;')
pattern=r'(?ms)^\.method public bounds\(IFF\)Landroid/graphics/RectF;\n.*?^\.end method'
assert len(re.findall(pattern,s))==1
s=re.sub(pattern,lambda m:'''.method public bounds(IFF)Landroid/graphics/RectF;
    .locals 1
    invoke-static {p0,p1,p2,p3},Lcom/zerosievert/test/ModernHud;->bounds(Lcom/zerosievert/test/ControlLayout;IFF)Landroid/graphics/RectF;
    move-result-object v0
    return-object v0
.end method''',s)
p.write_text(s)
# Replace the editor body, retain the Activity lifecycle and existing registration.
p=root/'ControlsActivity.smali';s=p.read_text()
pattern=r'(?ms)^\.method [^\n]*\bonCreate\(Landroid/os/Bundle;\)V\n.*?^\.end method'
m=re.search(pattern,s);assert m
call=re.search(r'(?m)^\s*invoke-super(?:/range)? \{[^\n]+\}, L[^;]+;->onCreate\(Landroid/os/Bundle;\)V[^\n]*$',m.group());assert call
s=s[:m.start()]+m.group().split('\n')[0]+'\n    .locals 0\n'+call.group()+'\n    invoke-static {p0},Lcom/zerosievert/test/ModernHud;->editor(Landroid/app/Activity;)V\n    return-void\n.end method'+s[m.end():]
# Old lifecycle methods may reference old UI fields. Replace onPause/onStop/onResume only
# when present, keeping the original super method. Do not replace unrelated methods.
for name in ('onResume','onPause','onStop','onDestroy'):
    m=re.search(r'(?ms)^\.method [^\n]*\b'+name+r'\(\)V\n.*?^\.end method',s)
    if m:
        c=re.search(r'(?m)^\s*invoke-super(?:/range)? \{[^\n]+\}, L[^;]+;->'+name+r'\(\)V[^\n]*$',m.group())
        if c:s=s[:m.start()]+m.group().split('\n')[0]+'\n    .locals 0\n'+c.group()+'\n    return-void\n.end method'+s[m.end():]
p.write_text(s)
# Route the original launcher content through the visual adapter. Existing click listeners remain the source of actions.
p=root/'LauncherActivity.smali';s=p.read_text()
pattern=r'(?m)^(\s*)invoke-virtual(?:/range)? \{([^{}]+)\}, L[^;]+;->setContentView\(Landroid/view/View;\)V$'
def launcher(m):
    # setContentView target is this Activity; perform original call before reading its content.
    return m.group()+'\n    invoke-static/range {p0 .. p0},Lcom/zerosievert/test/ModernHud;->decorateLauncher(Landroid/app/Activity;)V'
s,n=re.subn(pattern,launcher,s)
if not n:
    m=re.search(r'(?ms)^\.method [^\n]*\bonCreate\(Landroid/os/Bundle;\)V\n.*?^\.end method',s);assert m
    body=m.group().replace('    return-void','    invoke-static/range {p0 .. p0},Lcom/zerosievert/test/ModernHud;->decorateLauncher(Landroid/app/Activity;)V\n    return-void')
    s=s[:m.start()]+body+s[m.end():]
# Storage Access Framework result routing; existing launcher callbacks stay intact.
m=re.search(r'(?ms)^\.method [^\n]*\bonActivityResult\(IILandroid/content/Intent;\)V\n.*?^\.end method',s)
call='    invoke-static/range {p0 .. p3},Lcom/zerosievert/test/ModernHud;->activityResult(Landroid/app/Activity;IILandroid/content/Intent;)V\n'
if m:
    body=m.group()
    regs=re.search(r'(?m)^    \.(?:locals|registers) \d+[^\n]*\n',body)
    assert regs, 'onActivityResult register declaration missing'
    body=body[:regs.end()]+call+body[regs.end():]
    s=s[:m.start()]+body+s[m.end():]
else:
    superclass=re.search(r'(?m)^\.super (L[^;]+;)',s)[1]
    s+='\n.method protected onActivityResult(IILandroid/content/Intent;)V\n    .locals 0\n    invoke-super {p0,p1,p2,p3},'+superclass+'->onActivityResult(IILandroid/content/Intent;)V\n'+call+'    return-void\n.end method\n'
p.write_text(s)
# Both rendering and hit-testing use the active profile. Existing native Xbox actions are untouched.
p=root/'TouchOverlay.smali';s=p.read_text()
pat=r'(?m)^(    iget-object (v\d+|p\d+), p0, Lcom/zerosievert/test/TouchOverlay;->layout:Lcom/zerosievert/test/ControlLayout;)$'
s=re.sub(pat,lambda m:m[1]+'\n    invoke-static/range {'+m[2]+' .. '+m[2]+'},Lcom/zerosievert/test/ModernHud;->activeLayout(Lcom/zerosievert/test/ControlLayout;)Lcom/zerosievert/test/ControlLayout;\n    move-result-object '+m[2],s)
# Prepare on install and update real dimensions before the original method mutates arguments.
anchor='    invoke-direct {v1, p0}, Lcom/zerosievert/test/TouchOverlay;-><init>(Landroid/app/Activity;)V'
assert s.count(anchor)==1
s=s.replace(anchor,anchor+'\n    invoke-static {p0},Lcom/zerosievert/test/ModernHud;->prepare(Landroid/content/Context;)V')
anchor='.method protected onSizeChanged(IIII)V\n    .locals 2'
assert s.count(anchor)==1
s=s.replace(anchor,anchor+'\n    invoke-static/range {p0 .. p2},Lcom/zerosievert/test/ModernHud;->viewport(Landroid/view/View;II)V')
anchor='    iget v9, v3, Lcom/zerosievert/test/ControlLayout$Placement;->opacity:F'
assert s.count(anchor)==1
s=s.replace(anchor,anchor+'\n    invoke-static {v9},Lcom/zerosievert/test/ModernHud;->alpha(F)F\n    move-result v9')
# onDraw uses local v6 as the live canvas on some branches; p1 is restored on the draw-loop path.
a=s.index('.method protected onDraw(');b=s.index('.end method',a)
part=s[a:b]
anchor='    :cond_0\n    return-void'
assert part.count(anchor)==1
part=part.replace(anchor,'    :cond_0\n    invoke-static/range {p0 .. p1},Lcom/zerosievert/test/ModernHud;->drawMode(Landroid/view/View;Landroid/graphics/Canvas;)V\n    return-void')
s=s[:a]+part+s[b:]
a=s.index('.method public onTouchEvent(');b=s.index('.end method',a)
part=s[a:b]
anchor='    .line 56\n    iget-object v1, p0, Lcom/zerosievert/test/TouchOverlay;->settings:Landroid/graphics/RectF;'
assert part.count(anchor)==1
part=part.replace(anchor,'''    invoke-static {p0,v0,p1},Lcom/zerosievert/test/ModernHud;->menuTap(Landroid/view/View;FF)Z
    move-result v1
    if-eqz v1,:mode_not_pressed
    invoke-direct {p0},Lcom/zerosievert/test/TouchOverlay;->releaseAll()V
    return v5
    :mode_not_pressed
'''+anchor)
# Touch events can aim without clicking in combat. Menu mode keeps the original gestures.
part=re.sub(r'(?m)^    invoke-static \{(\w+), (\w+)\}, Lcom/zerosievert/test/NativeInput;->mouse\(IZ\)V$',r'    invoke-static {p0, \1, \2},Lcom/zerosievert/test/ModernHud;->touchMouse(Landroid/view/View;IZ)V',part)
assert part.count('->touchMouse(Landroid/view/View;IZ)V')==2
s=s[:a]+part+s[b:]
s=s.replace('Lcom/zerosievert/test/NativeInput;->move(FF)V','Lcom/zerosievert/test/ModernHud;->move(FF)V')
# Absolute aim hides the right analog stick in combat without changing saved layouts.
a=s.index('.method private hit(FF)I');b=s.index('.end method',a);part=s[a:b]
anchor='    :cond_0\n    iget-object v1, p0, Lcom/zerosievert/test/TouchOverlay;->layout:'
assert part.count(anchor)==1
part=part.replace(anchor,'''    :cond_0
    invoke-static {p0,v0},Lcom/zerosievert/test/ModernHud;->hideAimStick(Landroid/view/View;I)Z
    move-result v1
    if-nez v1,:cond_1
    iget-object v1, p0, Lcom/zerosievert/test/TouchOverlay;->layout:''')
s=s[:a]+part+s[b:]
a=s.index('.method protected onDraw(');b=s.index('.end method',a);part=s[a:b]
anchor='    :cond_1\n    sget-object v3, Lcom/zerosievert/test/ControlLayout;->DEFINITIONS:'
assert part.count(anchor)==1
part=part.replace(anchor,'''    :cond_1
    invoke-static {p0,v1},Lcom/zerosievert/test/ModernHud;->hideAimStick(Landroid/view/View;I)Z
    move-result v3
    if-eqz v3,:zs_aim_draw
    move-object v6,p1
    goto/16 :goto_5
    :zs_aim_draw
    sget-object v3, Lcom/zerosievert/test/ControlLayout;->DEFINITIONS:''')
s=s[:a]+part+s[b:]
# Cancel delayed touch gesture on focus loss, switching profile, or system cancellation.
a=s.index('.method private releaseAll()V');b=s.index('.end method',a);part=s[a:b]
part=re.sub(r'(?m)^    invoke-static(?:/range)? \{[^\n]*\}, Lcom/zerosievert/test/NativeInput;->mouse\(IZ\)V$', '    invoke-static {},Lcom/zerosievert/test/ModernHud;->cancelMouse()V',part)
# Always cancel even if there was no pointer registered.
part=re.sub(r'(\.locals \d+\n)',r'\1    invoke-static {},Lcom/zerosievert/test/ModernHud;->cancelMouse()V\n',part,count=1)
s=s[:a]+part+s[b:]
p.write_text(s)
print('Modern HUD compiled and linked:',len(generated),'classes; shared geometry, manual menu profile, global opacity, context-touch gesture and launcher UI.')

# Intercept only absolute Sony touchpad events before ordinary touchscreen/gamepad handling.
# Android builds exposing the touchpad solely as a relative mouse are intentionally left alone.
p=root/'ControllerBridge.smali';s=p.read_text()
anchor='.method public static dispatchMotion(Landroid/view/MotionEvent;)Z\n    .locals 6'
assert s.count(anchor)==1
s=s.replace(anchor,anchor+'''
    invoke-static {p0},Lcom/zerosievert/test/ModernHud;->sonyTouch(Landroid/view/MotionEvent;)Z
    move-result v0
    if-eqz v0,:sony_passthrough
    return v0
    :sony_passthrough
''')
p.write_text(s)
p=root/'TouchOverlay.smali';s=p.read_text()
anchor='.method public onTouchEvent(Landroid/view/MotionEvent;)Z\n    .locals 11'
assert s.count(anchor)==1
s=s.replace(anchor,anchor+'''
    invoke-static {p1},Lcom/zerosievert/test/ModernHud;->sonyTouch(Landroid/view/MotionEvent;)Z
    move-result v0
    if-eqz v0,:sony_touch_passthrough
    return v0
    :sony_touch_passthrough
''')
p.write_text(s)
# Both physical and touch D-pad directions pass through this single native gamepad sink.
# Preserve Android KEYCODE_DPAD_DOWN (20) and log down/up delivery for device diagnosis.
p=root/'ControllerBridge$1.smali';s=p.read_text()
a=s.index('.method public button(IZ)V');b=s.index('.end method',a);body=s[a:b]
anchor='    const v0, 0x5a530001'
assert body.count(anchor)==1
body=body.replace(anchor,'''
    const/16 v1,0x14
    if-ne p1,v1,:dpad_trace_done
    const-string v0,"ZSController"
    if-eqz p2,:dpad_release_trace
    const-string v1,"Dpad DOWN -> native key 20 press"
    goto :dpad_log
    :dpad_release_trace
    const-string v1,"Dpad DOWN -> native key 20 release"
    :dpad_log
    invoke-static {v0,v1},Landroid/util/Log;->i(Ljava/lang/String;Ljava/lang/String;)I
    :dpad_trace_done
'''+anchor)
s=s[:a]+body+s[b:];p.write_text(s)
print('Sony absolute touchpad mapping and native DOWN diagnostics installed.')

# Physical-controller visibility gates are runtime-only, preserving saved button geometry.
p=root/'TouchOverlay.smali';s=p.read_text()
anchor='.method private releaseAll()V'
assert s.count(anchor)==1
s=s.replace(anchor,'.method public releaseAll()V')
# A method changed from private to public must move into the virtual method table
# and all existing direct callsites must become virtual invocations.
m=re.search(r'(?ms)^\.method public releaseAll\(\)V\n.*?^\.end method\n?',s)
assert m
body=m.group()
s=s[:m.start()]+s[m.end():]
s+='\n'+body
s=re.sub(r'(?m)^(\s*)invoke-direct(/range)? (\{[^\n]+\}), Lcom/zerosievert/test/TouchOverlay;->releaseAll\(\)V$',lambda a:a[1]+'invoke-virtual'+(a[2] or '')+' '+a[3]+', Lcom/zerosievert/test/TouchOverlay;->releaseAll()V',s)
# Existing injected calls do not have a space after comma.
s=re.sub(r'(?m)^(\s*)invoke-direct(/range)? (\{[^\n]+\}),Lcom/zerosievert/test/TouchOverlay;->releaseAll\(\)V$',lambda a:a[1]+'invoke-virtual'+(a[2] or '')+' '+a[3]+',Lcom/zerosievert/test/TouchOverlay;->releaseAll()V',s)
# Attach after the overlay is added to the root view.
anchor='    invoke-virtual {v0, v1, p0}, Landroid/view/ViewGroup;->addView(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V'
assert s.count(anchor)==1
s=s.replace(anchor,anchor+'\n    invoke-static {v1},Lcom/zerosievert/test/ModernHud;->attachHud(Landroid/view/View;)V')
anchor='.method protected onDetachedFromWindow()V\n    .locals 1'
assert s.count(anchor)==1
s=s.replace(anchor,anchor+'\n    invoke-static {p0},Lcom/zerosievert/test/ModernHud;->detachHud(Landroid/view/View;)V')
anchor='.method public onWindowFocusChanged(Z)V\n    .locals 0'
assert s.count(anchor)==1
s=s.replace(anchor,anchor+'\n    invoke-static {p0,p1},Lcom/zerosievert/test/ModernHud;->windowFocus(Landroid/view/View;Z)V')
anchor='.method protected onDraw(Landroid/graphics/Canvas;)V\n    .locals 14'
assert s.count(anchor)==1
s=s.replace(anchor,anchor+'''
    invoke-static/range {p0 .. p0},Lcom/zerosievert/test/ModernHud;->hideTouch(Landroid/view/View;)Z
    move-result v0
    if-eqz v0,:hud_draw_visible
    return-void
    :hud_draw_visible
''')
anchor='.method private hit(FF)I\n    .locals 4'
assert s.count(anchor)==1
s=s.replace(anchor,anchor+'''
    invoke-static {p0},Lcom/zerosievert/test/ModernHud;->hideTouch(Landroid/view/View;)Z
    move-result v0
    if-eqz v0,:hud_hit_visible
    const/4 v0,-0x1
    return v0
    :hud_hit_visible
''')
# Skip hidden gear/profile buttons but retain direct finger/mouse interaction and Sony touchpad.
anchor='    invoke-static {p0,v0,p1},Lcom/zerosievert/test/ModernHud;->menuTap(Landroid/view/View;FF)Z'
assert s.count(anchor)==1
s=s.replace(anchor,'''
    invoke-static {p0},Lcom/zerosievert/test/ModernHud;->hideTouch(Landroid/view/View;)Z
    move-result v1
    if-nez v1,:cond_f
'''+anchor)
# Ensure listener cleanup even when destroy is called before window detachment.
anchor='    sget-object v0, Lcom/zerosievert/test/TouchOverlay;->instance:Lcom/zerosievert/test/TouchOverlay;\n\n    invoke-virtual {v0}, Lcom/zerosievert/test/TouchOverlay;->releaseAll()V'
if anchor in s:
    s=s.replace(anchor,anchor+'\n    invoke-static {v0},Lcom/zerosievert/test/ModernHud;->detachHud(Landroid/view/View;)V',1)
p.write_text(s)
# Update any other direct releaseAll callsites on the overlay, including synthetic accessors.
for p in root.glob('TouchOverlay*.smali'):
    s=p.read_text()
    s=re.sub(r'(?m)^(\s*)invoke-direct(/range)? (\{[^\n]+\}),\s*Lcom/zerosievert/test/TouchOverlay;->releaseAll\(\)V$',lambda a:a[1]+'invoke-virtual'+(a[2] or '')+' '+a[3]+', Lcom/zerosievert/test/TouchOverlay;->releaseAll()V',s)
    p.write_text(s)
print('Physical input-device listener, HUD draw/hit gating, and focus-return render refresh linked.')

# Route real keyboard and mouse events through the already established native
# input bridge; retain existing physical-pad and touch paths.
p=root/'ControllerBridge.smali';s=p.read_text()
anchor='.method public static dispatchKey(Landroid/view/KeyEvent;)Z\n    .locals 5'
assert s.count(anchor)==1
s=s.replace(anchor,anchor+'''
    invoke-static {p0},Lcom/zerosievert/test/ModernHud;->desktopKey(Landroid/view/KeyEvent;)Z
    move-result v0
    if-eqz v0,:desktop_key_passthrough
    return v0
    :desktop_key_passthrough
''')
anchor='.method public static dispatchMotion(Landroid/view/MotionEvent;)Z\n    .locals 6'
assert s.count(anchor)==1
s=s.replace(anchor,anchor+'''
    invoke-static {p0},Lcom/zerosievert/test/ModernHud;->desktopMouse(Landroid/view/MotionEvent;)Z
    move-result v0
    if-eqz v0,:desktop_mouse_passthrough
    return v0
    :desktop_mouse_passthrough
''')
p.write_text(s)
p=root/'TouchOverlay.smali';s=p.read_text()
anchor='.method public onTouchEvent(Landroid/view/MotionEvent;)Z\n    .locals 11'
assert s.count(anchor)==1
s=s.replace(anchor,anchor+'''
    invoke-static {p1},Lcom/zerosievert/test/ModernHud;->desktopMouse(Landroid/view/MotionEvent;)Z
    move-result v0
    if-eqz v0,:desktop_touch_passthrough
    return v0
    :desktop_touch_passthrough
''')
for method in ('onHoverEvent','onGenericMotionEvent'):
    if not re.search(r'(?m)^\.method .* '+method+r'\(Landroid/view/MotionEvent;\)Z$',s):
        s+='\n.method public '+method+'(Landroid/view/MotionEvent;)Z\n    .locals 1\n    invoke-static {p1},Lcom/zerosievert/test/ModernHud;->desktopMouse(Landroid/view/MotionEvent;)Z\n    move-result v0\n    if-eqz v0,:super_event\n    return v0\n    :super_event\n    invoke-super {p0,p1},Landroid/view/View;->'+method+'(Landroid/view/MotionEvent;)Z\n    move-result v0\n    return v0\n.end method\n'
p.write_text(s)
print('Physical keyboard and absolute mouse movement/left/right clicks linked; wheel retains original runner routing.')


