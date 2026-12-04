"""Add Android 17's official prefer_angle metadata to a binary manifest.
Preserve existing string indices, resource IDs, nodes and all other APK entries."""
import struct as st, zipfile, copy, hashlib, sys
from pathlib import Path
U16=lambda b,o:st.unpack_from('<H',b,o)[0]
U32=lambda b,o:st.unpack_from('<I',b,o)[0]
pack=lambda *v:st.pack('<'+'I'*len(v),*v)
NO=0xffffffff
URI='http://schemas.android.com/apk/res/android'
KEY='com.android.graphics.driver.prefer_angle'
def patch(data, app_label='Zero Sievert Experimental', version_name='2.7 Experimental', version_code=27):
    assert U16(data,0)==3 and U16(data,2)==8 and U32(data,4)==len(data)
    chunks=[];pos=8
    while pos<len(data):
        size=U32(data,pos+4);assert size>=8 and pos+size<=len(data)
        chunks.append(data[pos:pos+size]);pos+=size
    assert pos==len(data)
    pi=next(i for i,c in enumerate(chunks) if U16(c,0)==1)
    pool=chunks[pi];hs=U16(pool,2)
    count,sc,flags,ss,styles=st.unpack_from('<5I',pool,8)
    assert hs==28 and sc==0 and styles==0, 'unexpected styled XML pool'
    offsets=[U32(pool,hs+4*i) for i in range(count)]
    content=pool[ss:]
    utf8=bool(flags&256)
    def readlen8(b,o):
        a=b[o]
        return (((a&127)<<8)|b[o+1],o+2) if a&128 else (a,o+1)
    def decode(o):
        if utf8:
            _,o=readlen8(content,o);n,o=readlen8(content,o)
            return content[o:o+n].decode('utf8')
        n=U16(content,o);o+=2
        if n&0x8000:n=((n&0x7fff)<<16)|U16(content,o);o+=2
        return content[o:o+n*2].decode('utf-16-le')
    strings=[decode(o) for o in offsets]
    assert KEY not in strings,'already opted in'
    mi=next(i for i,c in enumerate(chunks) if U16(c,0)==0x180)
    rm=chunks[mi];assert U16(rm,2)==8
    ids=[U32(rm,o) for o in range(8,len(rm),4)]
    def index(name,resid=None):
        nonlocal content
        for i,v in enumerate(strings):
            if v==name and (resid is None or (i<len(ids) and ids[i]==resid)):return i
        i=len(strings);strings.append(name);offsets.append(len(content))
        if utf8:
            b=name.encode('utf8');n=len(name.encode('utf-16-le'))//2
            def l8(n):
                assert n<32768
                return bytes([n]) if n<128 else bytes([128|(n>>8),n&255])
            content+=l8(n)+l8(len(b))+b+b'\0'
        else:
            b=name.encode('utf-16-le');n=len(b)//2;assert n<32768
            content+=st.pack('<H',n)+b+b'\0\0'
        if resid is not None:
            ids.extend([0]*max(0,i+1-len(ids)));ids[i]=resid
        return i
    ns=index(URI);tag=index('meta-data');name=index('name',0x01010003);value=index('value',0x01010024);key=index(KEY)
    # Release identity for the experimental Android port (not the original PC game).
    release_name=index(app_label)
    release_version=index(version_name)
    changed=set()
    for i,chunk in enumerate(chunks):
        if U16(chunk,0)!=0x102:continue
        element=strings[U32(chunk,20)]
        if element not in ('manifest','application','activity','activity-alias'):continue
        node=bytearray(chunk)
        base=16+U16(node,24);size=U16(node,26);num=U16(node,28)
        assert size==20
        attrs={}
        for j in range(num):
            at=base+j*size
            n=U32(node,at+4)
            if n<len(ids):attrs[ids[n]]=at
        def set_attr(rid,raw,typ,val):
            at=attrs.get(rid)
            if at is None:return False
            node[at+8:at+20]=pack(raw)+st.pack('<HBBI',8,0,typ,val)
            return True
        if element=='manifest':
            assert set_attr(0x0101021b,NO,0x10,version_code),'versionCode missing'
            assert set_attr(0x0101021c,release_version,3,release_version),'versionName missing'
            changed.add('version')
        elif element=='application':
            assert set_attr(0x01010001,release_name,3,release_name),'application label missing'
            changed.add('label')
        else:
            # If the launcher has its own label, keep it consistent with the app.
            for rid in (0x01010003,0x01010202):
                at=attrs.get(rid)
                if at is not None:
                    raw=U32(node,at+8)
                    if raw<len(strings) and strings[raw].endswith('LauncherActivity'):
                        set_attr(0x01010001,release_name,3,release_name)
        chunks[i]=bytes(node)
    assert changed=={'version','label'}
    # Keep existing string indices and all unrelated attributes intact.
    start=28+4*len(offsets);content+=b'\0'*((-len(content))%4)
    chunks[pi]=st.pack('<HH6I',1,28,start+len(content),len(offsets),0,flags&~1,start,0)+pack(*offsets)+content
    chunks[mi]=st.pack('<HHI',0x180,8,8+4*len(ids))+pack(*ids)
    def attr(n,raw,typ,val):return pack(ns,n,raw)+st.pack('<HBBI',8,0,typ,val)
    node=st.pack('<HHIII',0x102,16,76,0,NO)+pack(NO,tag)+st.pack('<6H',20,20,2,0,0,0)+attr(name,key,3,key)+attr(value,NO,0x12,NO)
    end=st.pack('<HHIII',0x103,16,24,0,NO)+pack(NO,tag)
    matches=[i for i,c in enumerate(chunks) if U16(c,0)==0x103 and strings[U32(c,20)]=='application']
    assert len(matches)==1
    chunks[matches[0]:matches[0]]=[node,end]
    result=b''.join(chunks)
    return st.pack('<HHI',3,8,8+len(result))+result
def digest(z,n):
    with z.open(n) as f:return hashlib.file_digest(f,'sha256').hexdigest()

if __name__ == "__main__":
    src,dst=map(Path,sys.argv[1:3])
    with zipfile.ZipFile(src) as a,zipfile.ZipFile(dst,'w',allowZip64=False) as b:
        for entry in a.infolist():
            if entry.filename=='AndroidManifest.xml':b.writestr(copy.copy(entry),patch(a.read(entry)))
            else:
                with a.open(entry) as r,b.open(copy.copy(entry),'w') as w:
                    while chunk:=r.read(1024*1024):w.write(chunk)
    with zipfile.ZipFile(src) as a,zipfile.ZipFile(dst) as b:
        assert set(a.namelist())==set(b.namelist())
        for n in a.namelist():
            if n!='AndroidManifest.xml':assert digest(a,n)==digest(b,n),n
        assert b.testzip() is None
    print('ANGLE manifest added; every other APK entry preserved byte-for-byte')
