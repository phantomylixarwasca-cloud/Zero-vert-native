"""Private regression run: original menu and control editor only, no game data."""
import re,subprocess,sys,tempfile,time,uuid,xml.etree.ElementTree as ET,zipfile
from pathlib import Path
pkg='app.localport.loader'
base='/sdcard/Android/data/'+pkg+'/files/instances'
def adb(*a,verify=True,data=None):
    proc=subprocess.run(['adb',*map(str,a)],input=data,stdout=subprocess.PIPE,stderr=subprocess.STDOUT)
    text=proc.stdout.decode(errors='replace').strip()
    if verify and proc.returncode:raise RuntimeError('adb '+str(a[:3])+' '+text[-500:])
    return text
def tree():
    adb('shell','uiautomator','dump','/data/local/tmp/ui.xml',verify=False)
    try:return ET.fromstring(adb('exec-out','cat','/data/local/tmp/ui.xml')).findall('.//node')
    except ET.ParseError:return []
def tap(t):
    for n in tree():
        if n.get('text','').casefold()==t.casefold():
            x,y,X,Y=map(int,re.findall(r'\d+',n.get('bounds')));adb('shell','input','tap',(x+X)//2,(y+Y)//2);return True
    return False
def wait_click(t,timeout=100):
    end=time.monotonic()+timeout
    while time.monotonic()<end:
        if tap(t):return
        time.sleep(.6)
    print('visible', [v.get('text') for v in tree() if v.get('text')])
    raise RuntimeError('screen missing '+t)
def shell(script):return adb('shell',script)
arm='arm64-v8a' in shell('getprop ro.product.cpu.abilist')
print('Emulator ABI set:',shell('getprop ro.product.cpu.abilist'))
if not arm:
    print('This image cannot exercise the ARM runtime');sys.exit(0)
adb('install','--abi','arm64-v8a',sys.argv[1]);adb('install','--abi','arm64-v8a',sys.argv[2])
adb('shell','am','start','-W','-n',pkg+'/.LibraryActivity')
wait_click('Usar motor ya instalado')
for _ in range(60):
    if shell('run-as '+pkg+' ls no_backup/engine-v1/ready 2>/dev/null || true').endswith('ready'):break
    time.sleep(2)
else:raise RuntimeError('Local runtime migration did not finish')
print('Verified local engine and HUD imported')
adb('root');adb('wait-for-device')
assert shell('id -u').strip()=='0','This private emulator test needs a debuggable system image'
base='/data/media/0/Android/data/'+pkg+'/files/instances'
instance=shell('ls '+base).splitlines()[0].strip()
assert re.fullmatch('[a-f0-9-]{36}', instance),instance
version=str(uuid.uuid4());root=base+'/'+instance;v=root+'/versions/'+version
# A sparse fixture selects the native host UI but is never offered to the game VM.
shell('mkdir -p '+v+'/assets && truncate -s 375855256 '+v+'/assets/game.droid && printf %s '+version+' > '+root+'/current')
pack=Path(tempfile.gettempdir())/'private-menu.pack'
with zipfile.ZipFile(pack,'w') as z:z.writestr('assets/bridge-probe.txt','LocalPort menu fixture')
adb('push',pack,'/data/local/tmp/probe.pack')
shell('cp /data/local/tmp/probe.pack '+v+'/content.pack && chown -R media_rw:media_rw '+root+' && restorecon -RF '+root)
adb('shell','am','force-stop',pkg);adb('shell','am','start','-W','-n',pkg+'/.LibraryActivity')
wait_click('Abrir juego y controles')
try:
    wait_click('Personalizar controles',40)
    time.sleep(1); current=shell("dumpsys activity activities | grep -E 'mResumedActivity|topResumedActivity' | head -1")
    assert 'ControlsActivity' in current,current
    print('Original Android launcher and original touch-control editor opened.')
except Exception:
    print(adb('logcat','-d','-t','2000','AndroidRuntime:E','ResourcesManager:E','*:S')[-12000:])
    raise
