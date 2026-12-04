from pathlib import Path
import zipfile
R=Path(__file__).resolve().parent.parent;P=R/'project';O=R/'output';O.mkdir(exist_ok=True)
allowed={'.py','.java','.csx','.md','.json','.txt'}
with zipfile.ZipFile(O/'ZERO-Sievert-Android-codigo-0.2.zip','w',zipfile.ZIP_DEFLATED,compresslevel=9) as z:
    for f in P.rglob('*'):
        if not f.is_file():continue
        rel=f.relative_to(P)
        if rel.parts[0] in {'build','signing'} or any(s.startswith('.') for s in rel.parts) or f.suffix not in allowed:continue
        z.write(f,'project/'+rel.as_posix())
    if (O/'SHA256SUMS.txt').exists():z.write(O/'SHA256SUMS.txt','SHA256SUMS.txt')
with zipfile.ZipFile(O/'ZERO-Sievert-firma-prueba-PRIVADA.zip','w',zipfile.ZIP_DEFLATED) as z:
    for name in ['zero-sievert-test.p12','password.txt']:
        f=P/'signing'/name
        if f.exists():z.write(f,'signing/'+name)
    z.writestr('NO-PUBLICAR.txt','Clave privada de la app com.zerosievert.experimental. Conservar para firmar actualizaciones. No publicar con el codigo.\n')
with zipfile.ZipFile(O/'ZERO-Sievert-Android-codigo-0.2.zip') as source,zipfile.ZipFile(R/'zero-sievert-android-avance.zip','w',zipfile.ZIP_DEFLATED) as target:
    for item in source.infolist():target.writestr(item.filename,source.read(item.filename))
print('Source and signing backup prepared.')
