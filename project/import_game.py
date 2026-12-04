#!/usr/bin/env python3
"""Import a legally obtained game ZIP for the offline APK build; never runs ZIP contents."""
from pathlib import Path, PurePosixPath
import argparse, hashlib, shutil, tempfile, zipfile, stat
EXPECTED='0b6edb8a24f7cb3d4e863f7156b24d371b5472739f275c088ccb7a122d271bb0'
LIMIT=8*1024**3
ALLOWED={'.win','.dat','.bin','.ogg','.mp4','.json','.csv','.ui','.png','.ttf','.otf'}
def import_game(source, destination, expected=EXPECTED):
    source=Path(source);destination=Path(destination)
    if destination.exists():raise ValueError('Destination already exists; move it aside first')
    destination.parent.mkdir(parents=True,exist_ok=True)
    with zipfile.ZipFile(source) as z:
        entries={};total=0
        for e in z.infolist():
            name=e.filename.rstrip('/');p=PurePosixPath(name)
            if not name or '\\' in name or ':' in name or any(part in ('','.','..') for part in name.split('/')) or p.is_absolute() or stat.S_ISLNK(e.external_attr>>16):raise ValueError('Unsafe ZIP path: '+name)
            if name in entries:raise ValueError('Duplicate ZIP entry: '+name)
            entries[name]=e;total+=e.file_size
            if len(entries)>50000 or total>LIMIT:raise ValueError('ZIP exceeds limits')
        candidates=[n for n,e in entries.items() if not e.is_dir() and PurePosixPath(n).name=='data.win']
        if len(candidates)!=1:raise ValueError('Expected exactly one data.win')
        prefix=PurePosixPath(candidates[0]).parent
        with tempfile.TemporaryDirectory(dir=destination.parent) as tmp:
            stage=Path(tmp)/'game';stage.mkdir()
            for name,e in entries.items():
                if e.is_dir():continue
                p=PurePosixPath(name)
                if not p.is_relative_to(prefix):continue
                rel=p.relative_to(prefix)
                if any(s.startswith('.') or s=='Modding Documentation' for s in rel.parts) or rel.suffix.lower() not in ALLOWED:continue
                out=stage.joinpath(*rel.parts);out.parent.mkdir(parents=True,exist_ok=True)
                with z.open(e) as src,out.open('xb') as dst:shutil.copyfileobj(src,dst)
            with (stage/'data.win').open('rb') as handle:actual=hashlib.file_digest(handle,'sha256').hexdigest()
            if actual!=expected:raise ValueError('Unsupported data.win SHA256: '+actual)
            for asset in ('ZS_boot.mp4','ZS_menu.mp4'):
                if not (stage/asset).is_file():raise ValueError('Missing game asset: '+asset)
            stage.rename(destination)
    return destination
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('zip',type=Path);args=p.parse_args()
    print('Imported:',import_game(args.zip,Path(__file__).resolve().parent.parent/'game/ZERO Sievert'))
