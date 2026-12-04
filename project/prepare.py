from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
from html.parser import HTMLParser
import urllib.request, urllib.parse, zipfile, os, subprocess
ROOT=Path(__file__).resolve().parent.parent
TOOLS=ROOT/'tools';TOOLS.mkdir(exist_ok=True)
def fetch(url,path):
    if path.exists():return
    request=urllib.request.Request(url,headers={'User-Agent':'Mozilla/5.0'})
    with urllib.request.urlopen(request,timeout=60) as source:
        if 'text/html' in source.headers.get('Content-Type','') and 'drive.google.com' in url:
            class Form(HTMLParser):
                def __init__(self):super().__init__();self.action='';self.inputs={}
                def handle_starttag(self,tag,attrs):
                    d=dict(attrs)
                    if tag=='form' and d.get('id')=='download-form':self.action=d['action']
                    if tag=='input' and d.get('type')=='hidden':self.inputs[d['name']]=d.get('value','')
            form=Form();form.feed(source.read().decode());assert form.action
            return fetch(form.action+'?'+urllib.parse.urlencode(form.inputs),path)
        with path.open('wb') as target:
            while chunk:=source.read(4*1024*1024):target.write(chunk)
    print('Downloaded',path.name,path.stat().st_size,flush=True)
def safe_extract(path,dest,game=False):
    with zipfile.ZipFile(path) as z:
        for item in z.infolist():
            p=Path(item.filename)
            if p.is_absolute() or '..' in p.parts:raise ValueError('Invalid ZIP path')
            if (item.external_attr>>16)&0o170000==0o120000:raise ValueError('ZIP symlink')
            if game and (p.suffix.lower() in {'.exe','.dll','.valve','.cmd','.bat','.ps1'} or 'Modding Documentation' in p.parts or any(s.startswith('.') for s in p.parts)):continue
            z.extract(item,dest)
jobs=[
('https://github.com/UnderminersTeam/UndertaleModTool/releases/download/0.9.2.0/UTMT_CLI_v0.9.2.0-Ubuntu.zip','utmt.zip','utmt'),
('https://github.com/iBotPeaches/Apktool/releases/download/v3.0.3/apktool_3.0.3.jar','apktool.jar',None),
('https://raw.githubusercontent.com/znm2500/GameMaker-Mobiler/main/GMS2%20APK/2024.14.apk','runner-template-2024.14.apk',None),
('https://repo.maven.apache.org/maven2/org/eclipse/jdt/ecj/3.33.0/ecj-3.33.0.jar','ecj.jar',None),
('https://dl.google.com/android/repository/platform-36_r02.zip','platform.zip','platform'),
('https://dl.google.com/android/repository/build-tools_r36_linux.zip','build-tools.zip','build-tools')]
def job(info):
    url,name,directory=info;path=TOOLS/name
    if directory=='game' and (ROOT/'game/ZERO Sievert/data.win').is_file():
        print('Using local ZERO Sievert game files (download skipped)',flush=True)
        return
    fetch(url,path)
    if directory:safe_extract(path,ROOT/'game' if directory=='game' else TOOLS/directory,directory=='game')
with ThreadPoolExecutor(max_workers=4) as pool:list(pool.map(job,jobs))
for path in [TOOLS/'utmt/UndertaleModCli',TOOLS/'build-tools/android-16/zipalign',TOOLS/'build-tools/android-16/aapt',TOOLS/'build-tools/android-16/aapt2']:
    path.chmod(0o755)
subprocess.run(['java','-jar',str(TOOLS/'apktool.jar'),'d','-f',str(TOOLS/'runner-template-2024.14.apk'),'-o',str(TOOLS/'runner-template')],check=True)
print('PREPARED',flush=True)
