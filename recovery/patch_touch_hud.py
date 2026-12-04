#!/usr/bin/env python3
from pathlib import Path
import re, struct, sys
root=Path(sys.argv[1])/'smali_classes2/com/zerosievert/test'
layout=root/'ControlLayout.smali'
s=layout.read_text()
# id: center x, center y, diameter in the existing 1536x716 reference space, label
spec={
 'ls':(0.125,0.765,244,'Movimiento'),
 'rs':(0.835,0.765,222,'Mira'),
 'l2':(0.099,0.4,84,'MIRA'),
 'l1':(0.769,0.085,76,'L1'),
 'r2':(0.875,0.49,100,'FUEGO'),
 'r1':(0.719,0.085,76,'R1'),
 'l3':(0.737,0.55,82,'CORRER'),
 'r3':(0.97,0.195,76,'MODO'),
 'a':(0.95,0.66,78,'USAR'),
 'b':(0.773,0.91,78,'B'),
 'x':(0.716,0.74,84,'RECARGA'),
 'y':(0.797,0.49,84,'ARMA'),
 'up':(0.29,0.615,52,'▲'),
 'down':(0.29,0.76,52,'▼'),
 'left':(0.256,0.687,52,'◀'),
 'right':(0.324,0.687,52,'▶'),
 'select':(0.83,0.085,76,'MOCHILA'),
 'start':(0.96,0.085,76,'MENÚ'),
}
def fhex(f): return '0x%08x'%struct.unpack('>I',struct.pack('>f',f))[0]
for id,(x,y,d,label) in spec.items():
    pattern=r'(    new-instance v\d+, Lcom/zerosievert/test/ControlLayout\$Definition;\n)(.*?)(    invoke-direct/range [^\n]+\n)'
    matches=[m for m in re.finditer(pattern,s,re.S) if re.search(r'const-string v\d+, "'+re.escape(id)+r'"',m[2])]
    assert len(matches)==1,id
    m=matches[0]; block=m[2]
    base=int(re.search(r'new-instance v(\d+)',m[1])[1])
    # Some constructor parameters reuse registers assigned in earlier blocks.
    # Set every visual parameter explicitly immediately before its constructor.
    import json
    block += '\n    const-string v'+str(base+2)+', '+json.dumps(label,ensure_ascii=True)+'\n'
    for offset,value in [(3,x),(4,y),(5,d),(6,d)]:
        block += f'    const v{base+offset}, {fhex(value)}\n'
    block += '\n'
    s=s[:m.start(2)]+block+s[m.end(2):]
# Preserve old saved layout under its old key and start new defaults under a new key.
assert s.count('"touch_pad"')==2
s=s.replace('"touch_pad"','"touch_pad_hud_v2"')
layout.write_text(s)
p=root/'PadPainter.smali'
s=p.read_text()
# Replace paint body with circle renderer, preserving method ABI and actual hit bounds.
start=s.index('.method public control(')
end=s.index('.end method',start)+len('.end method')
method=r'''.method public control(Landroid/graphics/Canvas;Lcom/zerosievert/test/ControlLayout$Definition;Landroid/graphics/RectF;FZFFZ)V
    .locals 10
    iget-object v0, p0, Lcom/zerosievert/test/PadPainter;->p:Landroid/graphics/Paint;
    invoke-virtual {p3}, Landroid/graphics/RectF;->centerX()F
    move-result v1
    invoke-virtual {p3}, Landroid/graphics/RectF;->centerY()F
    move-result v2
    invoke-virtual {p3}, Landroid/graphics/RectF;->width()F
    move-result v3
    invoke-virtual {p3}, Landroid/graphics/RectF;->height()F
    move-result v4
    invoke-static {v3,v4}, Ljava/lang/Math;->min(FF)F
    move-result v3
    const/high16 v4, 0x3f000000
    mul-float/2addr v3,v4
    sget-object v5, Landroid/graphics/Paint$Style;->FILL:Landroid/graphics/Paint$Style;
    invoke-virtual {v0,v5}, Landroid/graphics/Paint;->setStyle(Landroid/graphics/Paint$Style;)V
    const v5, -0xeeeeef
    invoke-virtual {v0,v5}, Landroid/graphics/Paint;->setColor(I)V
    const/high16 v5, 0x43660000
    mul-float/2addr v5,p4
    float-to-int v5,v5
    invoke-virtual {v0,v5}, Landroid/graphics/Paint;->setAlpha(I)V
    invoke-virtual {p1,v1,v2,v3,v0}, Landroid/graphics/Canvas;->drawCircle(FFFLandroid/graphics/Paint;)V
    sget-object v5, Landroid/graphics/Paint$Style;->STROKE:Landroid/graphics/Paint$Style;
    invoke-virtual {v0,v5}, Landroid/graphics/Paint;->setStyle(Landroid/graphics/Paint$Style;)V
    const v5, 0x3d75c28f
    mul-float/2addr v5,v3
    const/high16 v6, 0x3f800000
    invoke-static {v5,v6}, Ljava/lang/Math;->max(FF)F
    move-result v5
    invoke-virtual {v0,v5}, Landroid/graphics/Paint;->setStrokeWidth(F)V
    const v6, -0x262627
    if-nez p5, :gold
    iget-object v7,p2,Lcom/zerosievert/test/ControlLayout$Definition;->id:Ljava/lang/String;
    const-string v8,"r2"
    invoke-virtual {v7,v8},Ljava/lang/String;->equals(Ljava/lang/Object;)Z
    move-result v8
    if-nez v8,:gold
    const-string v8,"l3"
    invoke-virtual {v7,v8},Ljava/lang/String;->equals(Ljava/lang/Object;)Z
    move-result v8
    if-nez v8,:gold
    goto :edge
    :gold
    const v6, -0x2600
    :edge
    invoke-virtual {v0,v6}, Landroid/graphics/Paint;->setColor(I)V
    const/high16 v6, 0x437f0000
    mul-float/2addr v6,p4
    float-to-int v6,v6
    invoke-virtual {v0,v6}, Landroid/graphics/Paint;->setAlpha(I)V
    sub-float v7,v3,v5
    invoke-virtual {p1,v1,v2,v7,v0}, Landroid/graphics/Canvas;->drawCircle(FFFLandroid/graphics/Paint;)V
    sget-object v5,Landroid/graphics/Paint$Style;->FILL:Landroid/graphics/Paint$Style;
    invoke-virtual {v0,v5},Landroid/graphics/Paint;->setStyle(Landroid/graphics/Paint$Style;)V
    const/4 v5,-0x1
    invoke-virtual {v0,v5},Landroid/graphics/Paint;->setColor(I)V
    invoke-virtual {v0,v6},Landroid/graphics/Paint;->setAlpha(I)V
    invoke-virtual {p2},Lcom/zerosievert/test/ControlLayout$Definition;->stick()Z
    move-result v5
    if-eqz v5,:label
    const v5,0x3f19999a
    mul-float/2addr v5,v3
    mul-float v7,p6,v5
    add-float/2addr v7,v1
    mul-float v8,p7,v5
    add-float/2addr v8,v2
    const v5,0x3ed70a3d
    mul-float/2addr v5,v3
    const v9,-0x454546
    invoke-virtual {v0,v9},Landroid/graphics/Paint;->setColor(I)V
    invoke-virtual {v0,v6},Landroid/graphics/Paint;->setAlpha(I)V
    invoke-virtual {p1,v7,v8,v5,v0},Landroid/graphics/Canvas;->drawCircle(FFFLandroid/graphics/Paint;)V
    goto :done
    :label
    sget-object v5,Landroid/graphics/Paint$Align;->CENTER:Landroid/graphics/Paint$Align;
    invoke-virtual {v0,v5},Landroid/graphics/Paint;->setTextAlign(Landroid/graphics/Paint$Align;)V
    iget-object v5,p2,Lcom/zerosievert/test/ControlLayout$Definition;->label:Ljava/lang/String;
    const v7,0x3ed70a3d
    mul-float/2addr v7,v3
    invoke-virtual {v0,v7},Landroid/graphics/Paint;->setTextSize(F)V
    invoke-virtual {v0,v5},Landroid/graphics/Paint;->measureText(Ljava/lang/String;)F
    move-result v8
    const v9,0x3fcccccd
    mul-float/2addr v9,v3
    cmpg-float v3,v9,v8
    if-lez v3,:fit
    goto :baseline
    :fit
    div-float/2addr v9,v8
    mul-float/2addr v7,v9
    invoke-virtual {v0,v7},Landroid/graphics/Paint;->setTextSize(F)V
    :baseline
    invoke-virtual {v0},Landroid/graphics/Paint;->ascent()F
    move-result v3
    invoke-virtual {v0},Landroid/graphics/Paint;->descent()F
    move-result v7
    add-float/2addr v3,v7
    mul-float/2addr v3,v4
    sub-float/2addr v2,v3
    invoke-virtual {p1,v5,v1,v2,v0},Landroid/graphics/Canvas;->drawText(Ljava/lang/String;FFLandroid/graphics/Paint;)V
    :done
    return-void
.end method'''
# p0..p8 map to v10..v18; use low-register copies for invokes and arithmetic.
# With 10 locals p6/p7/p8 exceed nibble-register encodings. Alias them to locals
# at point of use, using move/from16 (p4,p5 remain <=15).
method=method.replace('    mul-float v7,p6,v5','    move/from16 v7,p6\n    mul-float/2addr v7,v5').replace('    mul-float v8,p7,v5','    move/from16 v8,p7\n    mul-float/2addr v8,v5')
# Correct fit condition: shrink only if text exceeds available width.
method=method.replace('    cmpg-float v3,v9,v8\n    if-lez v3,:fit\n    goto :baseline','    cmpg-float v3,v9,v8\n    if-ltz v3,:fit\n    goto :baseline')
p.write_text(s[:start]+method+s[end:])
print('HUD patch applied: 18 existing inputs preserved; visual changes only.')


# Install vector pictograms in the existing renderer; no input bindings are changed.
from shutil import copyfile
icons=Path(__file__).with_name('HudIcons.smali')
assert icons.is_file()
copyfile(icons,root/'HudIcons.smali')
s=p.read_text()
anchor='    :label\n'
assert s.count(anchor)==1
s=s.replace(anchor,anchor+'''    invoke-static {p1,p2,p3,v0}, Lcom/zerosievert/test/HudIcons;->draw(Landroid/graphics/Canvas;Lcom/zerosievert/test/ControlLayout$Definition;Landroid/graphics/RectF;Landroid/graphics/Paint;)Z
    move-result v5
    if-nez v5,:done
''')
# The normal text fallback is retained for L1 and up/down.
p.write_text(s)
print('HUD vector icons installed; Xbox gamepad event paths unchanged.')


# Keep the standalone control editor in landscape, without changing launcher/game orientation.
editor=root/'ControlsActivity.smali'
assert editor.is_file(),editor
s=editor.read_text()
m=re.search(r'(?ms)^\.method [^\n]*\bonCreate\(Landroid/os/Bundle;\)V\n.*?^\.end method',s)
assert m,'ControlsActivity.onCreate not found'
body=m.group()
# The editor may already request portrait. Override only this Activity's requests.
body=re.sub(r'(?m)^(\s*)invoke-virtual(/range)? (\{[^\n]+\}), L[^;]+;->setRequestedOrientation\(I\)V$',lambda a:a[1]+'invoke-static'+(a[2] or '')+' '+a[3]+', Lcom/zerosievert/test/ControlsActivity;->editorLandscapeIgnored(Landroid/app/Activity;I)V',body)
supercall=re.search(r'(?m)^\s*invoke-super(?:/range)? \{[^\n]+\}, L[^;]+;->onCreate\(Landroid/os/Bundle;\)V[^\n]*$',body)
assert supercall,'ControlsActivity super.onCreate not found'
body=body[:supercall.end()]+'\n    invoke-static/range {p0 .. p0}, Lcom/zerosievert/test/ControlsActivity;->editorLandscape(Landroid/app/Activity;)V\n'+body[supercall.end():]
s=s[:m.start()]+body+s[m.end():]
s+="""
.method private static editorLandscape(Landroid/app/Activity;)V
    .locals 2
    invoke-virtual {p0}, Landroid/app/Activity;->getRequestedOrientation()I
    move-result v0
    const/4 v1, 0x6
    if-eq v0, v1, :done
    invoke-virtual {p0, v1}, Landroid/app/Activity;->setRequestedOrientation(I)V
    :done
    return-void
.end method

.method private static editorLandscapeIgnored(Landroid/app/Activity;I)V
    .locals 0
    invoke-static {p0}, Lcom/zerosievert/test/ControlsActivity;->editorLandscape(Landroid/app/Activity;)V
    return-void
.end method
"""
editor.write_text(s)
print('ControlsActivity now requests sensor landscape; launcher and game untouched.')


# Add a second independent hit target for RT. PadState already aggregates contacts
# by action, so releasing one finger must not release a still-held second RT.
s=layout.read_text()
old='    const/16 v0, 0x12\n\n    new-array v0, v0, [Lcom/zerosievert/test/ControlLayout$Definition;'
assert s.count(old)==1
s=s.replace(old,old.replace('0x12','0x13'))
anchor='    sput-object v0, Lcom/zerosievert/test/ControlLayout;->DEFINITIONS:[Lcom/zerosievert/test/ControlLayout$Definition;'
assert s.count(anchor)==1
new='''    new-instance v1, Lcom/zerosievert/test/ControlLayout$Definition;
    const-string v2, "fire_left"
    const-string v3, "FUEGO"
    const v4, '''+fhex(.225)+'''
    const v5, '''+fhex(.40)+'''
    const v6, '''+fhex(106)+'''
    const v7, '''+fhex(106)+'''
    const/4 v8, -0x3
    invoke-direct/range {v1 .. v8}, Lcom/zerosievert/test/ControlLayout$Definition;-><init>(Ljava/lang/String;Ljava/lang/String;FFFFI)V
    const/16 v2, 0x12
    aput-object v1, v0, v2

'''
s=s.replace(anchor,new+anchor)
layout.write_text(s)
# Both RT controls draw the same fire pictogram (fallback when PNGs unavailable).
icons=root/'HudIcons.smali'
s=icons.read_text()
anchor='    new-instance v1,Landroid/graphics/Path;'
assert s.count(anchor)==1
s=s.replace(anchor,'''    const-string v2,"fire_left"
    invoke-virtual {v0,v2},Ljava/lang/String;->equals(Ljava/lang/Object;)Z
    move-result v2
    if-eqz v2,:icon_id_ready
    const-string v0,"r2"
    :icon_id_ready
'''+anchor)
icons.write_text(s)
# The native GamepadHandler_API19 declares BACK (4) and SELECT (109) as
# aliases of the same gamepad bit (0x10). Test the native back alias instead
# of injecting TAB or emitting two potentially conflicting toggle events.
sink=root/'ControllerBridge$1.smali'
s=sink.read_text()
anchor='    const v0, 0x5a530001\n\n    if-eqz p2, :cond_1'
assert s.count(anchor)==1
s=s.replace(anchor,'''    const v0, 0x5a530001
    const/16 v1, 0x6d
    if-ne p1, v1, :view_mapped
    const/4 p1, 0x4
    :view_mapped
    if-eqz p2, :cond_1''')
a=s.index('.method public button(IZ)V')
b=s.index('.end method',a)
s=s[:a]+s[a:b].replace('.locals 1','.locals 2',1)+s[b:]
sink.write_text(s)
print('Added independent left RT and native gamepad View alias; no keyboard fallback.')


# Unified directional-pad hit geometry and dedicated optional map/PDA shortcuts.
s=layout.read_text()
old='    const/16 v0, 0x13\n\n    new-array v0, v0, [Lcom/zerosievert/test/ControlLayout$Definition;'
assert s.count(old)==1
s=s.replace(old,old.replace('0x13','0x15'))
anchor='    sput-object v0, Lcom/zerosievert/test/ControlLayout;->DEFINITIONS:[Lcom/zerosievert/test/ControlLayout$Definition;'
assert s.count(anchor)==1
extra=''
for idx,id,label,cx,cy,action in [(19,'map','Mapa',.895,.085,22),(20,'pda','PDA',.970,.32,21)]:
    extra+=f'''    new-instance v1, Lcom/zerosievert/test/ControlLayout$Definition;
    const-string v2, "{id}"
    const-string v3, "{label}"
    const v4, {fhex(cx)}
    const v5, {fhex(cy)}
    const v6, {fhex(76)}
    const v7, {fhex(76)}
    const/16 v8, {hex(action)}
    invoke-direct/range {{v1 .. v8}}, Lcom/zerosievert/test/ControlLayout$Definition;-><init>(Ljava/lang/String;Ljava/lang/String;FFFFI)V
    const/16 v2, {hex(idx)}
    aput-object v1, v0, v2

'''
s=s.replace(anchor,extra+anchor)
anchor='.method public bounds(IFF)Landroid/graphics/RectF;'
assert s.count(anchor)==1
s=s.replace(anchor,'.method private rawBounds(IFF)Landroid/graphics/RectF;')
s+=r'''
.method public bounds(IFF)Landroid/graphics/RectF;
    .locals 5
    const/16 v0,0xd
    if-lt p1,v0,:original
    const/16 v0,0xf
    if-gt p1,v0,:original
    const/16 v0,0xc
    invoke-direct {p0,v0,p2,p3},Lcom/zerosievert/test/ControlLayout;->rawBounds(IFF)Landroid/graphics/RectF;
    move-result-object v1
    invoke-virtual {v1},Landroid/graphics/RectF;->width()F
    move-result v2
    invoke-virtual {v1},Landroid/graphics/RectF;->height()F
    move-result v3
    const/4 v4,0x0
    const/16 v0,0xd
    if-ne p1,v0,:side
    add-float/2addr v3,v3
    goto :offset
    :side
    const/16 v0,0xe
    if-ne p1,v0,:right
    neg-float v4,v2
    goto :offset
    :right
    move v4,v2
    :offset
    invoke-virtual {v1,v4,v3},Landroid/graphics/RectF;->offset(FF)V
    return-object v1
    :original
    invoke-direct {p0,p1,p2,p3},Lcom/zerosievert/test/ControlLayout;->rawBounds(IFF)Landroid/graphics/RectF;
    move-result-object v1
    return-object v1
.end method
'''
layout.write_text(s)

# Load the individual PNG resources as part of the HUD source patch itself.
import runpy
runpy.run_path(str(Path(__file__).with_name('embed_hud_textures.py')),run_name='__main__')
assert (root/'HudTextures.smali').is_file(), 'PNG HUD renderer missing'
assert 'HudTextures;->draw' in (root/'PadPainter.smali').read_text(), 'PNG HUD renderer not linked'
print('PNG HUD integration checks passed.')

# Build and link the modern editor and launcher after the existing sprite renderer.
runpy.run_path(str(Path(__file__).with_name('patch_modern_hud.py')),run_name='__main__')

# Record save-system identifiers for follow-up verification of native slot names.
import zipfile
with zipfile.ZipFile('reference.apk') as z:
    game_data=z.read('assets/game.droid')
save_symbols=sorted(set(m.group().decode('ascii') for m in re.finditer(rb'gml_(?:GlobalScript|Script|Object)_[A-Za-z0-9_]{3,150}',game_data) if re.search(rb'save|load.?game|slot',m.group(),re.I)))
print('SAVE SYSTEM CANDIDATES:',len(save_symbols))
for name in save_symbols[:100]: print(name)
file_candidates=sorted(set(m.group().decode('ascii') for m in re.finditer(rb'[A-Za-z0-9_./-]{2,80}\.(?:sav|save|json|ini|dat|bin)',game_data,re.I) if re.search(rb'save|slot|profile|character',m.group(),re.I)))
print('SAVE FILENAME CANDIDATES:',len(file_candidates))
for name in file_candidates[:80]:print(name)

print('Default combat HUD positions updated from user screenshot; existing saved preferences preserved.')

print('Build includes physical-controller auto-hide and non-destructive redraw after window focus returns.')

print('Includes explicit native save slot import, including empty slots and backup on replacement.')


# Register a genuine directional hat, not four synthetic button codes.
# Verified against GamepadHandler_API12: argument 7 is hat count; hat index 0,
# X is left(-1)/right(+1), Y is up(-1)/down(+1).
p=root/'ControllerBridge.smali'
s=p.read_text()
a=s.index('.method public static declared-synchronized ensureVirtualPad()V')
b=s.index('.end method',a)
body=s[a:b]
assert body.count('const/4 v8, 0x0')==1
assert body.count('const/16 v9, 0x7fff')==1
body=body.replace('const/4 v8, 0x0','const/4 v8, 0x1').replace('const/16 v9, 0x7fff','const/16 v9, 0x7ff')
anchor='    sput-boolean v0, Lcom/zerosievert/test/ControllerBridge;->registered:Z'
assert body.count(anchor)==1
body=body.replace(anchor,anchor+'\n    invoke-static {},Lcom/zerosievert/test/NativeHat;->reset()V')
s=s[:a]+body+s[b:]
p.write_text(s)
# A single aggregated sink handles both touch and hardware; never emit duplicate
# key and hat events for the same direction.
p=root/'ControllerBridge$1.smali'
s=p.read_text()
a=s.index('.method public button(IZ)V')
b=s.index('.end method',a)
body=s[a:b]
anchor='    :cond_0'
assert body.count(anchor)==1
body=body.replace(anchor,anchor+'''
    invoke-static {p1,p2},Lcom/zerosievert/test/NativeHat;->button(IZ)Z
    move-result v0
    if-eqz v0,:not_hat
    return-void
    :not_hat
''',1)
s=s[:a]+body+s[b:]
p.write_text(s)
(root/'NativeHat.smali').write_text(r'''
.class public final Lcom/zerosievert/test/NativeHat;
.super Ljava/lang/Object;
.field private static mask:I

.method public static reset()V
    .locals 1
    const/4 v0,0x0
    sput v0,Lcom/zerosievert/test/NativeHat;->mask:I
    invoke-static {},Lcom/zerosievert/test/NativeHat;->send()V
    return-void
.end method

.method public static button(IZ)Z
    .locals 4
    const/16 v0,0x13
    if-lt p0,v0,:no
    const/16 v1,0x16
    if-gt p0,v1,:no
    sub-int v0,p0,v0
    const/4 v1,0x1
    shl-int v2,v1,v0
    sget v3,Lcom/zerosievert/test/NativeHat;->mask:I
    if-eqz p1,:release
    or-int/2addr v3,v2
    goto :store
    :release
    not-int v2,v2
    and-int/2addr v3,v2
    :store
    sput v3,Lcom/zerosievert/test/NativeHat;->mask:I
    invoke-static {},Lcom/zerosievert/test/NativeHat;->send()V
    return v1
    :no
    const/4 v0,0x0
    return v0
.end method

.method private static send()V
    .locals 6
    sget v0,Lcom/zerosievert/test/NativeHat;->mask:I
    # x = right - left; y = down - up
    shr-int/lit8 v1,v0,0x3
    and-int/lit8 v1,v1,0x1
    shr-int/lit8 v2,v0,0x2
    and-int/lit8 v2,v2,0x1
    sub-int/2addr v1,v2
    shr-int/lit8 v2,v0,0x1
    and-int/lit8 v2,v2,0x1
    and-int/lit8 v3,v0,0x1
    sub-int/2addr v2,v3
    int-to-float v1,v1
    int-to-float v2,v2
    const v3,0x5a530001
    const/4 v4,0x0
    invoke-static {v3,v4,v1,v2},Lcom/yoyogames/runner/RunnerJNILib;->onGPNativeHat(IIFF)V
    return-void
.end method
''')
print('D-pad uses a registered native hat with all four directions and neutral release; analog axes unchanged.')


# Map direct touch/mouse coordinates into the actual framebuffer when Android
# stretches a fixed 16:9 buffer to the whole display. Keep the same native input ABI.
p=root/'TouchOverlay.smali';s=p.read_text()
pattern=r'(?ms)^\.method private movePointer\(FF\)V\n.*?^\.end method'
assert len(re.findall(pattern,s))==1
s=re.sub(pattern,lambda m:r'''.method private movePointer(FF)V
    .locals 2
    iget-object v0,p0,Lcom/zerosievert/test/TouchOverlay;->gameSurface:Landroid/view/View;
    if-nez v0,:surface_ready
    iget-object v0,p0,Lcom/zerosievert/test/TouchOverlay;->activity:Landroid/app/Activity;
    const v1,0x1020002
    invoke-virtual {v0,v1},Landroid/app/Activity;->findViewById(I)Landroid/view/View;
    move-result-object v0
    invoke-static {v0},Lcom/zerosievert/test/TouchOverlay;->findSurface(Landroid/view/View;)Landroid/view/View;
    move-result-object v0
    iput-object v0,p0,Lcom/zerosievert/test/TouchOverlay;->gameSurface:Landroid/view/View;
    :surface_ready
    invoke-static {p0,v0,p1,p2},Lcom/zerosievert/test/ModernHud;->touchMoveScreen(Landroid/view/View;Landroid/view/View;FF)V
    return-void
.end method''',s)
p.write_text(s)
print('Display modes linked: unchanged original, native full-size surface, fixed-buffer stretch; pointer transform follows surface.')


# Reloaded-inspired press response: shrink / brighten only the drawn sprite,
# leaving its real hit rectangle unchanged. Reuse one Paint for all sprites.
p=root/'HudTextures.smali';s=p.read_text()
anchor='    :normal_bounds\n'
assert s.count(anchor)==1
s=s.replace(anchor,anchor+'''
    invoke-static {v1,p4},Lcom/zerosievert/test/ModernHud;->pressedBounds(Landroid/graphics/RectF;Z)Landroid/graphics/RectF;
    move-result-object v1
    invoke-static {p3,p4},Lcom/zerosievert/test/ModernHud;->pressedAlpha(FZ)F
    move-result p3
''')
old='''    new-instance v4,Landroid/graphics/Paint;
    const/4 v5,0x3
    invoke-direct {v4,v5},Landroid/graphics/Paint;-><init>(I)V'''
assert s.count(old)==1
s=s.replace(old,'''    invoke-static {},Lcom/zerosievert/test/ModernHud;->texturePaint()Landroid/graphics/Paint;
    move-result-object v4''')
p.write_text(s)
p=root/'TouchOverlay.smali';s=p.read_text()
# One haptic pulse per newly pressed button, not on MOVE or repeated frames.
anchor='    :cond_13\n    iget-object p1, p0, Lcom/zerosievert/test/TouchOverlay;->contacts:Ljava/util/HashMap;'
assert s.count(anchor)==1
s=s.replace(anchor,'''    :cond_13
    invoke-static {p0},Lcom/zerosievert/test/ModernHud;->touchFeedback(Landroid/view/View;)V
    iget-object p1, p0, Lcom/zerosievert/test/TouchOverlay;->contacts:Ljava/util/HashMap;''')
# The D-pad sprite is drawn at the up-anchor. Light it when any direction is held.
a=s.index('.method protected onDraw(');b=s.index('.end method',a);body=s[a:b]
anchor='    :goto_3\n    move v6, v5'
assert body.count(anchor)==1
body=body.replace(anchor,'''    :goto_3
    const/16 v6,0xc
    if-ne v1,v6,:press_ready
    if-nez v10,:press_ready
    iget-object v6,p0,Lcom/zerosievert/test/TouchOverlay;->pad:Lcom/zerosievert/test/PadState;
    const/16 v8,0x14
    invoke-virtual {v6,v8},Lcom/zerosievert/test/PadState;->held(I)Z
    move-result v10
    if-nez v10,:press_ready
    const/16 v8,0x15
    invoke-virtual {v6,v8},Lcom/zerosievert/test/PadState;->held(I)Z
    move-result v10
    if-nez v10,:press_ready
    const/16 v8,0x16
    invoke-virtual {v6,v8},Lcom/zerosievert/test/PadState;->held(I)Z
    move-result v10
    :press_ready
    move v6, v5''')
s=s[:a]+body+s[b:];p.write_text(s)
print('Touch press visual response, haptic feedback and cached texture paint installed; native actions unchanged.')

print('Includes experimental hardware keyboard and mouse support through existing native input API.')

print('Includes GPU/EGL compatibility diagnostics, ANGLE test guide and graphics safe-mode preset.')

print('Includes game-surface refresh requests and real GL context diagnostic logging.')
