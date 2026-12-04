#!/usr/bin/env python3
"""Structural checks only. This does not execute Android or the game."""
from pathlib import Path
import hashlib,json,struct,subprocess,zipfile
R=Path(__file__).resolve().parent.parent;APK=R/'output/ZERO-Sievert-Android-0.2-experimental.apk'
def classes(data):
    assert data[:4]==b'dex\n'
    sc,so=struct.unpack_from('<II',data,56);tc,to=struct.unpack_from('<II',data,64);cc,co=struct.unpack_from('<II',data,96);strings=[]
    for i in range(sc):
        p=struct.unpack_from('<I',data,so+i*4)[0]
        while data[p]&128:p+=1
        p+=1;strings.append(data[p:data.index(b'\0',p)].decode('utf-8',errors='replace'))
    types=[strings[struct.unpack_from('<I',data,to+i*4)[0]] for i in range(tc)]
    return {types[struct.unpack_from('<I',data,co+i*32)[0]] for i in range(cc)}
with zipfile.ZipFile(APK) as z:
    assert z.testzip() is None
    names=z.namelist();assert len(names)==len(set(names))
    extra=classes(z.read('classes2.dex'));base=classes(z.read('classes.dex'))
    assert all(n.startswith('Lcom/zerosievert/test/') for n in extra)
    for n in ['TouchOverlay','NativeInput','Diagnostics','LauncherActivity','ArchiveTools','Settings']:assert 'Lcom/zerosievert/test/'+n+';' in extra
    for n in ['Lcom/company/game/RunnerActivity;','Lcom/yoyogames/runner/RunnerJNILib;','Landroidx/core/content/FileProvider;']:assert n in base
    assert not extra.intersection(base)
    assert hashlib.sha256(z.read('assets/game.droid')).hexdigest()==hashlib.file_digest((R/'project/game.droid').open('rb'),'sha256').hexdigest()
    for n in ['assets/ZS_boot.mp4','assets/ZS_menu.mp4']:assert z.getinfo(n).compress_type==zipfile.ZIP_STORED
    assert 'assets/gamedata_order.json' in names or 'assets/ZS_vanilla/gamedata_order.json' in names
    assert not any(n.lower().endswith(('.exe','.dll','.valve','steam_emu.ini')) for n in names)
    assert all(not n.startswith('/') and '..' not in Path(n).parts for n in names)
    lib=z.read('lib/arm64-v8a/libyoyo.so');assert lib[:6]==b'\x7fELF\x02\x01'
    phoff=struct.unpack_from('<Q',lib,32)[0];size,count=struct.unpack_from('<HH',lib,54);align=[]
    for i in range(count):
        pos=phoff+i*size
        if struct.unpack_from('<I',lib,pos)[0]==1:
            a=struct.unpack_from('<Q',lib,pos+48)[0];assert a>=16384;align.append(a)
sdk=R/'tools/build-tools/android-16';(sdk/'zipalign').chmod(0o755)
subprocess.run([str(sdk/'zipalign'),'-c','-P','16','4',str(APK)],check=True)
subprocess.run(['java','-jar',str(sdk/'lib/apksigner.jar'),'verify',str(APK)],check=True)
print(json.dumps({'result':'PASS','extra_classes':len(extra),'zip_entries':len(names),'elf_load_alignments':align,'runtime_device_tested':False},indent=2))
