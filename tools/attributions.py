"""Read the resolved Maven graph and preserve original redistributable notices inside the APK."""
from pathlib import Path
from io import BytesIO
import concurrent.futures
import re
import sys
import urllib.request
import xml.etree.ElementTree as ET
import zipfile

components, target, gradle = map(Path, sys.argv[1:])
target = target / 'META-INF/localport'
target.mkdir(parents=True,exist_ok=True)
cache = gradle / 'caches/modules-2/files-2.1'
repositories = ('https://repo.maven.apache.org/maven2/', 'https://dl.google.com/dl/android/maven2/')
# Some Android target publications delegate POM metadata to their common parent.
def licenses(group,name,ver,depth=0):
    if depth>6:
        raise ValueError('Maven parent loop')
    if not all(re.fullmatch(r'[a-zA-Z0-9_.+\-]+',t) for t in (group,name,ver)):
        raise ValueError((group,name,ver))
    namever=f'{name}-{ver}.pom'
    local=list((cache/group/name/ver).glob(f'*/{namever}'))
    if local:
        data=local[0].read_bytes()
    else:
        suffix='/'.join((group.replace('.','/'),name,ver,namever))
        for base in repositories:
            try:
                with urllib.request.urlopen(base+suffix,timeout=12) as response: data=response.read()
                break
            except OSError: pass
        else: raise ValueError(f'POM missing for {group}:{name}:{ver}')
    doc=ET.fromstring(data)
    for element in doc.iter(): element.tag=element.tag.split('}')[-1]
    out=[(e.findtext('name') or '',e.findtext('url') or '') for e in doc.findall('licenses/license')]
    if out:return out
    parent=doc.find('parent')
    if parent is not None:return licenses(*(parent.findtext(n) for n in ['groupId','artifactId','version']),depth+1)
    raise ValueError(f'License missing: {group}:{name}:{ver}')

def process(line):
    group,name,version,filename=line.split('\t')
    parts=licenses(group,name,version)
    key=f'{group}.{name}-{version}'
    text=' | '.join(n+' '+u for n,u in parts)
    known=('apache','bsd','mit license','massachusetts institute of technology','public domain','bouncy castle','0bsd','mozilla public license','eclipse public license','cc0','unlicense','isc license')
    if not (re.search(r'\bmit\b', text, re.I) or any(term in text.lower() for term in known)):
        raise ValueError(f'Check license of {key}: {text}')
    directory=target/'notices'/key
    def extract(archive, prefix=''):
        for info in archive.infolist():
            n=info.filename; b=n.rsplit('/',1)[-1]
            if not info.is_dir() and re.fullmatch(r'(LICENSE|LICENCE|NOTICE|COPYING|COPYRIGHT)([.\-][\w.\-]+)?',b,re.I) and info.file_size<2_000_000:
                directory.mkdir(parents=True,exist_ok=True)
                (directory/(prefix+re.sub(r'[^A-Za-z0-9._-]+','_',n)+'.txt')).write_bytes(archive.read(info))
            elif not prefix and n=='classes.jar':
                with zipfile.ZipFile(BytesIO(archive.read(info))) as sub:extract(sub,'jar-')
    with zipfile.ZipFile(filename) as z:extract(z)
    return f'{group}:{name}:{version}\t{text}'

with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
    report=sorted(pool.map(process, components.read_text().splitlines()))
(target/'components.tsv').write_text('\n'.join(report)+'\n')
print('Resolved attribution metadata for',len(report),'components.')
