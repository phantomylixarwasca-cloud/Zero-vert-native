"""Generate a VCDIFF from a supplied VM data file. Changed literals are numeric mobile graphics defaults only."""
import argparse
import hashlib
import mmap
import struct
from pathlib import Path

WINDOW = 4 * 1024 * 1024


def varint(value):
    groups = [value & 127]
    value >>= 7
    while value:
        groups.append(128 | (value & 127))
        value >>= 7
    return bytes(reversed(groups))


def make(source, destination):
    with open(source, 'rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as m:
        u32 = lambda p: struct.unpack_from('<I', m, p)[0]
        def string(p):
            return m[p:m.find(b'\0', p)].decode('utf-8', 'replace')
        if m[:4] != b'FORM' or u32(4) + 8 != len(m):
            raise ValueError('Not a supported VM data container')
        chunks, pos = {}, 8
        while pos < len(m):
            chunks[m[pos:pos+4]] = pos+8
            pos += 8+u32(pos+4)
        if pos != len(m):
            raise ValueError('Malformed chunk lengths')
        table = chunks[b'STRG']
        ids = {string(u32(table+4+4*i)+4):i for i in range(u32(table))}
        table = chunks[b'CODE']
        records = [u32(table+4+4*i) for i in range(u32(table))]
        script, = [p for p in records if string(u32(p))=='gml_GlobalScript___settings_init']
        start = script+12+struct.unpack_from('<i',m,script+12)[0]
        code = m[start:start+u32(script+4)]
        def locate(name):
            needle = struct.pack('<II', 0xc0060000, ids[name])
            if code.count(needle) != 2:
                raise ValueError('Unrecognized graphics setting: '+name)
            return start+code.index(needle)
        edits = {}
        for name, before, after in [('low spec',0,1),('dynamic grass',1,0),('fog rain',1,0)]:
            at = locate(name)-32
            if u32(at)!=0x840f0000+before or u32(at+4)!=0x07540000:
                raise ValueError('Unexpected VM default: '+name)
            edits[at]=bytes([after])
        at=locate('amount grass')-36
        if u32(at-4)!=0xc0000000 or struct.unpack_from('<d',m,at)[0]!=0.6:
            raise ValueError('Unexpected VM grass density')
        edits[at]=struct.pack('<d',0.35)
        delta=bytearray(b'\xd6\xc3\xc4\x00\x00')
        target=hashlib.sha256()
        for base in range(0,len(m),WINDOW):
            size=min(WINDOW,len(m)-base)
            inst,add,addr=bytearray(),bytearray(),bytearray()
            cursor=0
            def copy_to(end):
                nonlocal cursor
                if end>cursor:
                    inst.extend(b'\x13'+varint(end-cursor)); addr.extend(varint(cursor))
                    target.update(m[base+cursor:base+end]);cursor=end
            for pos,data in sorted(edits.items()):
                if base<=pos<base+size:
                    copy_to(pos-base)
                    inst.extend(b'\x01'+varint(len(data)));add.extend(data)
                    target.update(data);cursor+=len(data)
            copy_to(size)
            body=varint(size)+b'\0'+varint(len(add))+varint(len(inst))+varint(len(addr))+add+inst+addr
            delta.extend(b'\x01'+varint(size)+varint(base)+varint(len(body))+body)
        Path(destination).write_bytes(delta)
        print('source',hashlib.sha256(m).hexdigest(),'target',target.hexdigest(),'bytes',len(m),'patch',len(delta),'literal bytes',sum(map(len,edits.values())))
        return target.hexdigest()


if __name__ == '__main__':
    p=argparse.ArgumentParser();p.add_argument('data_win');p.add_argument('patch')
    args=p.parse_args();make(args.data_win,args.patch)
