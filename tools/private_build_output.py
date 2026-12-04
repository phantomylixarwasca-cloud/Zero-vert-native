"""Fallback for an exhausted Actions artifact quota on a private repository."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import zipfile

def git(*args, data=None):
    return subprocess.check_output(['git',*args],input=data).decode().strip()

root=Path('LocalPort.apk')
with tempfile.TemporaryDirectory() as work:
    compressed=Path(work)/'LocalPort.zip'
    with zipfile.ZipFile(compressed,'w',compression=zipfile.ZIP_DEFLATED,compresslevel=5) as z:z.write(root,root.name)
    meta={'commit':os.environ['GITHUB_SHA'],'apk_sha256':hashlib.sha256(root.read_bytes()).hexdigest(),
          'zip_sha256':hashlib.sha256(compressed.read_bytes()).hexdigest(),'parts':[]}
    entries=[]
    with compressed.open('rb') as stream:
        while chunk:=stream.read(240_000):
            name=f'part-{len(meta["parts"]):03d}'
            blob=git('hash-object','-w','--stdin',data=chunk)
            entries.append(f'100644 blob {blob}\t{name}\n');meta['parts'].append({'path':name,'sha':blob,'bytes':len(chunk)})
    manifest=git('hash-object','-w','--stdin',data=json.dumps(meta).encode())
    entries.append(f'100644 blob {manifest}\tmanifest.json\n')
    tree=git('mktree',data=''.join(entries).encode())
    commit=git('-c','user.name=LocalPort CI','-c','user.email=localport@users.noreply.github.com','commit-tree',tree,'-m','Verified Android preview build')
    branch=f'builds/localport-{os.environ["GITHUB_RUN_ID"]}-{os.environ["GITHUB_RUN_ATTEMPT"]}'
    git('push','origin',f'{commit}:refs/heads/{branch}')
    print('Private build output:',branch,'SHA256:',meta['apk_sha256'])
