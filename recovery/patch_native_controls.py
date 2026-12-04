#!/usr/bin/env python3
"""Apply extra native controls on the existing recovered HUD, without keyboard input."""
from pathlib import Path
import re,struct,sys
root=Path(sys.argv[1])/'smali_classes2/com/zerosievert/test'
p=root/'ControlLayout.smali'
s=p.read_text()
def fhex(f): return '0x%08x'%struct.unpack('>I',struct.pack('>f',f))[0]
# Add a second independent touch region with the identical RT action -3.
# PadState deduplicates held actions across touch pointer IDs.
m=re.search(r'(?ms)(^\.method static constructor <clinit>\(\)V\n.*?)(^    sput-object v0, Lcom/zerosievert/test/ControlLayout;->DEFINITIONS:.*?^\.end method)',s)
assert m
body=m[1]
assert 'const/16 v0, 0x12' in body
body=body.replace('const/16 v0, 0x12','const/16 v0, 0x13',1)
body+='\n'.join([
'    new-instance v1, Lcom/zerosievert/test/ControlLayout$Definition;',
'    const-string v2, "fire_left"',
'    const-string v3, "FUEGO"',
'    const v4, '+fhex(.21),
'    const v5, '+fhex(.43),
'    const v6, '+fhex(100.0),
'    const v7, '+fhex(100.0),
'    const/4 v8, -0x3',
'    invoke-direct/range {v1 .. v8}, Lcom/zerosievert/test/ControlLayout$Definition;-><init>(Ljava/lang/String;Ljava/lang/String;FFFFI)V',
'    const/16 v2, 0x12',
'    aput-object v1, v0, v2',
'',
])
s=s[:m.start(1)]+body+s[m.end(1):]
p.write_text(s)
# The original runner's GamepadHandler_API19 maps Android BACK (4) and
# BUTTON_SELECT (109) to the same gamepad capability bit 0x10.
# Try the other native key alias only, never Android keyboard or system back.
p=root/'ControllerBridge$1.smali'
s=p.read_text()
anchor='    const v0, 0x5a530001\n\n    if-eqz p2, :cond_1'
assert s.count(anchor)==1
s=s.replace(anchor,'''    const/16 v0, 0x6d
    if-ne p1, v0, :zs_native_normal
    const/4 p1, 0x4
    :zs_native_normal
    const v0, 0x5a530001

    if-eqz p2, :cond_1''')
p.write_text(s)
# New left fire uses the same visual icon as RT until the PNG skin is installed.
p=root/'HudIcons.smali'
s=p.read_text()
anchor='    iget-object v0,p1,Lcom/zerosievert/test/ControlLayout$Definition;->id:Ljava/lang/String;'
assert s.count(anchor)==1
s=s.replace(anchor,anchor+'''
    const-string v2,"fire_left"
    invoke-virtual {v0,v2},Ljava/lang/String;->equals(Ljava/lang/Object;)Z
    move-result v2
    if-eqz v2,:zs_icon_id_ready
    const-string v0,"r2"
    :zs_icon_id_ready''')
p.write_text(s)
print('Added independent left RT and experimental native View alias (4); no keyboard input.')
