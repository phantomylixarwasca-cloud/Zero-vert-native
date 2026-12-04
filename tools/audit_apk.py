"""Validate the distributable APK's allowlisted assets, native libraries and VCDIFF literal budget."""
import hashlib
import re
import sys
import zipfile
from pathlib import Path

with zipfile.ZipFile(sys.argv[1]) as apk:
    names = apk.namelist()
    assets = sorted(n for n in names if n.startswith('assets/') and not n.endswith('/'))
    assert assets == ['assets/PublicSuffixDatabase.list', 'assets/patch.xdelta'], assets
    libraries = sorted(n for n in names if n.startswith('lib/') and not n.endswith('/'))
    assert libraries and all(re.fullmatch(r'lib/(arm64-v8a|x86_64)/libzstd-jni-[0-9.\-]+\.so', n) or re.fullmatch(r'lib/(arm64-v8a|x86_64)/libzstd-jni\.so',n) for n in libraries), libraries
    assert not [n for n in names if n.lower().endswith(('.ogg','.win','.droid','.mp4','.ui','.dll','.exe'))]
    assert not [n for n in names if n.endswith(('.dll','.dylib')) or (n.endswith('.so') and n not in libraries)], 'Unexpected embedded native binary'
    patch=apk.read('assets/patch.xdelta')
    assert patch == Path(__file__).resolve().parents[1].joinpath('app/src/main/assets/patch.xdelta').read_bytes()
    source_root=Path(__file__).resolve().parents[1]
    catalog=apk.read("game-catalog.tsv")
    assert catalog == (source_root/'app/src/main/resources/game-catalog.tsv').read_bytes()
    assert len(catalog.splitlines()) == 581 and len(patch)==2233
    assert 'META-INF/localport/components.tsv' in names
    print(f'Payload OK: {len(patch)} bytes of VCDIFF, {len(catalog.splitlines())} hashes, native libraries: {libraries}')
    print('SHA256:',hashlib.sha256(Path(sys.argv[1]).read_bytes()).hexdigest())
