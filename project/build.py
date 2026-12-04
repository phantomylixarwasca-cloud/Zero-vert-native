#!/usr/bin/env python3
"""Build an ARM64 test APK; see README.md. No device runtime test is implied."""
from pathlib import Path
import hashlib,json,os,re,secrets,shutil,subprocess,zipfile
import xml.etree.ElementTree as ET
P=Path(__file__).resolve().parent;R=P.parent;T=R/'tools';B=P/'build';A=B/'app';O=R/'output'
SDK=T/'build-tools/android-16';ANDROID_JAR=T/'platform/android-36/android.jar';ID='com.zerosievert.experimental'
NS='{http://schemas.android.com/apk/res/android}';ET.register_namespace('android',NS[1:-1])
def run(*args):
    if str(args[0]).startswith(str(SDK)):Path(args[0]).chmod(0o755)
    print('Running',args[0],flush=True);subprocess.run([str(a) for a in args],check=True,cwd=R)
def hook(text,signature,code,end=False):
    start=text.index(signature);stop=text.index('.end method',start);part=text[start:stop]
    pos=part.rfind('    return-void') if end else part.index('\n',part.index('    .locals '))+1
    assert pos>=0
    return text[:start]+part[:pos]+code+part[pos:]+text[stop:]
B.mkdir(exist_ok=True);O.mkdir(exist_ok=True)
assert ANDROID_JAR.is_file(), 'Android SDK API 36 missing. Run prepare.py first.'
assert (P/'game.droid').is_file(), 'Missing project/game.droid: convert data.win with UndertaleModCli first.'
assert (R/'game/ZERO Sievert/data.win').is_file(), 'Missing local game files: put the legally obtained game in game/ZERO Sievert/.'

run('python3',P/'preflight.py','--stage','build')
if A.exists():shutil.rmtree(A)
shutil.copytree(T/'runner-template',A,ignore=shutil.ignore_patterns('build','dist'))
tree=ET.parse(A/'AndroidManifest.xml');root=tree.getroot();root.set('package',ID)
sdk_node=root.find('uses-sdk')
if sdk_node is None:sdk_node=ET.SubElement(root,'uses-sdk')
sdk_node.set(NS+'minSdkVersion','26');sdk_node.set(NS+'targetSdkVersion','36')
for e in root.iter():
    for k,v in list(e.attrib.items()):
        if v.startswith('com.company.game.') and v.endswith(('DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION','androidx-startup')):e.set(k,v.replace('com.company.game',ID,1))
app=root.find('application');app.set(NS+'label','ZERO Sievert · Prueba');app.set(NS+'icon','@drawable/zs_test_icon')
runner=app.find('activity');runner.set(NS+'screenOrientation','sensorLandscape');runner.set(NS+'exported','false')
for n in list(runner.findall('intent-filter')):runner.remove(n)
launcher=ET.SubElement(app,'activity',{NS+'name':'com.zerosievert.test.LauncherActivity',NS+'exported':'true',NS+'theme':'@android:style/Theme.Material.NoActionBar',NS+'screenOrientation':'sensorLandscape'})
f=ET.SubElement(launcher,'intent-filter');ET.SubElement(f,'action',{NS+'name':'android.intent.action.MAIN'});ET.SubElement(f,'category',{NS+'name':'android.intent.category.LAUNCHER'})
provider=ET.SubElement(app,'provider',{NS+'name':'androidx.core.content.FileProvider',NS+'authorities':ID+'.logs',NS+'exported':'false',NS+'grantUriPermissions':'true'})
ET.SubElement(provider,'meta-data',{NS+'name':'android.support.FILE_PROVIDER_PATHS',NS+'resource':'@xml/zs_log_paths'})
for name in ['INTERNET','ACCESS_NETWORK_STATE']:ET.SubElement(root,'uses-permission',{NS+'name':'android.permission.'+name})
tree.write(A/'AndroidManifest.xml',encoding='utf-8',xml_declaration=True)
(A/'res/xml').mkdir(exist_ok=True)
(A/'res/xml/zs_log_paths.xml').write_text('<paths xmlns:android="http://schemas.android.com/apk/res/android"><cache-path name="logs" path="shared-logs/"/></paths>')
(A/'res/drawable/zs_test_icon.xml').write_text('''<vector xmlns:android="http://schemas.android.com/apk/res/android" android:width="108dp" android:height="108dp" android:viewportWidth="108" android:viewportHeight="108"><path android:fillColor="#111619" android:pathData="M0,0H108V108H0Z"/><path android:fillColor="#E5AC61" android:pathData="M24,25H84V37L43,70H84V83H24V70L65,38H24Z"/></vector>''')
path=A/'apktool.yml';text=path.read_text()
for key,value in [('minSdkVersion','26'),('targetSdkVersion','36'),('versionCode','2'),('versionName','0.2.0-experimental')]:
    text,count=re.subn(r'(?m)^(\s*'+key+r':\s*).+$',lambda m:m.group(1)+"'"+value+"'",text)
    if count!=1:raise ValueError('Expected one apktool field: '+key)
path.write_text(text)
path=A/'res/values/strings.xml';path.write_text(path.read_text().replace('Created with GameMaker','ZERO Sievert · Prueba'))
path=A/'smali/com/company/game/RunnerActivity.smali';text=path.read_text()
text=hook(text,'.method public onCreate(Landroid/os/Bundle;)V','    invoke-static {p0}, Lcom/zerosievert/test/TouchOverlay;->install(Landroid/app/Activity;)V\n\n',True)
text=hook(text,'.method protected onPause()V','\n    invoke-static {}, Lcom/zerosievert/test/TouchOverlay;->pause()V\n');path.write_text(text)
path=A/'smali/com/company/game/RunnerApplication.smali';text=path.read_text();needle='    sget-boolean v0, Lcom/yoyogames/runner/RunnerJNILib;->ms_loadLibraryFailed:Z';assert text.count(needle)==1
path.write_text(text.replace(needle,'    invoke-static {p0}, Lcom/zerosievert/test/Diagnostics;->start(Landroid/content/Context;)V\n\n'+needle))
shutil.rmtree(A/'lib/x86_64');shutil.rmtree(A/'assets/dexopt',ignore_errors=True)
(A/'assets/options.ini').write_text('''[Android]
DisplayName="ZERO Sievert - Prueba"
MajorVersion=0
MinorVersion=2
BuildVersion=0
PackageDomain="com"
PackageCompany="zerosievert"
PackageProduct="experimental"
OrientLandscape=-1
OrientPortrait=0
OrientLandscapeFlipped=-1
OrientPortraitFlipped=0
Debug=False
YYUse24Bit=0
SplashscreenTime=0
SleepMargin=4
YYiCadeSupport=TRUE
UseShaders=True
''')
classes=B/'classes';dex=B/'dex'
for d in (classes,dex):shutil.rmtree(d,ignore_errors=True);d.mkdir()
sources=sorted((P/'java').rglob('*.java'))+sorted((P/'compile-stubs').rglob('*.java'))
run('java','-jar',T/'ecj.jar','-8','-encoding','UTF-8','-bootclasspath',ANDROID_JAR,'-d',classes,*sources)
run('java','-cp',SDK/'lib/d8.jar','com.android.tools.r8.D8','--lib',ANDROID_JAR,'--min-api','26','--output',dex,*sorted((classes/'com/zerosievert/test').rglob('*.class')))
run('java','-jar',T/'apktool.jar','b','--no-crunch',A,'-o',B/'shell.apk')
game=R/'game/ZERO Sievert';allowed={'.dat','.bin','.ogg','.mp4','.json','.csv','.ui','.png','.ttf','.otf'};assets=[]
for path in sorted(game.rglob('*')):
    if not path.is_file():continue
    rel=path.relative_to(game)
    if any(s.startswith('.') for s in rel.parts) or rel.parts[0]=='Modding Documentation' or path.suffix.lower() not in allowed:continue
    assets.append((path,'assets/'+rel.as_posix()))
# Replace rather than duplicate resources already present in the APK template.
replacement_names={'assets/game.droid','classes2.dex'}|{name for _,name in assets}
assert len(replacement_names)==len(assets)+2, 'Asset names are not unique'
with zipfile.ZipFile(B/'shell.apk') as source,zipfile.ZipFile(B/'unsigned.apk','w',zipfile.ZIP_DEFLATED,compresslevel=6,allowZip64=False) as target:
    for info in source.infolist():
        if info.filename in replacement_names:continue
        if info.filename.upper().startswith('META-INF/') and info.filename.upper().endswith(('.RSA','.DSA','.SF','MANIFEST.MF')):continue
        target.writestr(info,source.read(info.filename))
    target.write(dex/'classes.dex','classes2.dex');target.write(P/'game.droid','assets/game.droid')
    for path,name in assets:target.write(path,name,compress_type=zipfile.ZIP_STORED if path.suffix.lower()=='.mp4' else zipfile.ZIP_DEFLATED)
with zipfile.ZipFile(B/'unsigned.apk') as staged:
    all_names=staged.namelist()
    assert len(all_names)==len(set(all_names)), 'Duplicate APK entries'

print('Assets',len(assets),flush=True)
key=P/'signing/zero-sievert-test.p12';password=P/'signing/password.txt';key.parent.mkdir(exist_ok=True)
if not key.exists():
    if not password.exists():password.write_text(secrets.token_urlsafe(32)+'\n')
    password.chmod(0o600)
    run('keytool','-genkeypair','-keystore',key,'-storepass:file',password,'-alias','zs-test','-keyalg','RSA','-keysize','2048','-validity','10000','-dname','CN=ZERO Sievert Experimental Test, O=Personal Test, C=ZZ','-storetype','PKCS12')
apk=O/'ZERO-Sievert-Android-0.2-experimental.apk'
run(SDK/'zipalign','-P','16','-f','4',B/'unsigned.apk',B/'aligned.apk')
run('java','-jar',SDK/'lib/apksigner.jar','sign','--ks',key,'--ks-pass','file:'+str(password),'--ks-key-alias','zs-test','--out',apk,B/'aligned.apk')
run('java','-jar',SDK/'lib/apksigner.jar','verify','--verbose','--print-certs',apk)
run(SDK/'zipalign','-c','-P','16','4',apk)
with zipfile.ZipFile(apk) as z:assert z.testzip() is None
sha=hashlib.file_digest(apk.open('rb'),'sha256').hexdigest()
(O/'SHA256SUMS.txt').write_text(sha+'  '+apk.name+'\n')
(P/'build-report.json').write_text(json.dumps({'application_id':ID,'version':'0.2.0-experimental','apk_bytes':apk.stat().st_size,'sha256':sha,'game_asset_count':len(assets),'architecture':'arm64-v8a','sdk':{'min':26,'target':36},'runtime_device_tested':False},indent=2)+'\n')
print('APK_READY',apk,flush=True)
