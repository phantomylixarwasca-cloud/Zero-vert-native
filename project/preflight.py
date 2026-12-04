#!/usr/bin/env python3
"""Check required game and SDK files before attempting experimental Android build."""
from pathlib import Path
import argparse, hashlib, sys
p=argparse.ArgumentParser()
p.add_argument('--stage', choices=['sources','build'], default='sources')
a=p.parse_args()
root=Path(__file__).resolve().parent.parent
sources=root/'project'
game=root/'game/ZERO Sievert'
tools=root/'tools'
expected='0b6edb8a24f7cb3d4e863f7156b24d371b5472739f275c088ccb7a122d271bb0'
checks=[('Scripts del proyecto', sources/'android-compat.csx'),('Archivo original data.win',game/'data.win')]
if a.stage=='build':
    checks += [('Juego adaptado game.droid',sources/'game.droid'),('Plantilla Android',tools/'runner-template/AndroidManifest.xml'),('Android SDK 36',tools/'platform/android-36/android.jar'),('build-tools apksigner',tools/'build-tools/android-16/lib/apksigner.jar'),('ECJ Java',tools/'ecj.jar'),('Apktool',tools/'apktool.jar')]
missing=False
for label,path in checks:
    ok=path.is_file()
    print(('OK     ' if ok else 'FALTA  ')+label+' — '+str(path))
    missing |= not ok
if (game/'data.win').is_file():
    with (game/'data.win').open('rb') as handle: digest=hashlib.file_digest(handle,'sha256').hexdigest()
    print('data.win SHA256:',digest)
    if digest!=expected:
        missing=True;print('INCOMPATIBLE: versión distinta a la adaptada originalmente. Revisar antes de aplicar los parches.')
if a.stage=='build':
    for name in ('ZS_boot.mp4','ZS_menu.mp4'):
        path=game/name
        if not path.is_file():print('FALTA  Recurso externo — '+name);missing=True
if missing:sys.exit(1)
print('PREFLIGHT_OK; no es una prueba de ejecución en Android.')
