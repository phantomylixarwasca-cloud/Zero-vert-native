"""Read-only atlas metadata audit for the verified private reference.
No extraction of game artwork or source code; no edits to the executable.
TGIN field layouts: see UndertaleModLib/Models/UndertaleTextureGroupInfo.cs.
"""
import collections
import hashlib
import json
import struct
import zipfile
from pathlib import Path

def require(ok, message):
    if not ok:
        raise ValueError(message)

with zipfile.ZipFile("reference.apk") as apk:
    info=apk.getinfo("assets/game.droid")
    require(info.file_size < 512*1024*1024,"unexpected game data size")
    d=apk.read(info)
    require(hashlib.sha256(d).hexdigest()=="a3c80dd8a2852e7364804132985fc007dcc1c334ad75dfacba2ab488d8c3d9b5","unknown game data")
    # Identify editable configuration locations, but print no file contents.
    matches=collections.defaultdict(list)
    terms=(b"dynamic_grass",b"s_tree5",b"dynamic_props",b"dynamic_trees",b"amount grass",b"low spec",b"resolution scaling")
    for item in apk.infolist():
        if item.file_size>8*1024*1024 or not item.filename.lower().endswith((".json",".ui",".ini",".gml",".txt",".csv",".xml",".yy")):
            continue
        data=apk.read(item).lower()
        for term in terms:
            if term in data: matches[term.decode()].append(item.filename)
    print("EDITABLE CONFIG MATCHES",json.dumps({k:v[:25] for k,v in matches.items()},sort_keys=True))
    print("TEXTURE ARCHIVE FORMATS",json.dumps(dict(collections.Counter(Path(n.filename).suffix.lower() for n in apk.infolist() if n.filename.lower().endswith((".png",".ktx",".ktx2",".dds",".pvr",".astc",".webp"))))))

def u32(p):
    require(0<=p<=len(d)-4,"out-of-range uint32")
    return struct.unpack_from("<I",d,p)[0]

require(d[:4]==b"FORM" and u32(4)+8==len(d),"invalid FORM")
chunks={}
p=8
while p<len(d):
    require(p+8<=len(d),"truncated chunk")
    tag=d[p:p+4].decode("ascii")
    end=p+8+u32(p+4)
    require(tag not in chunks and end<=len(d),"invalid chunk range")
    chunks[tag]=(p+8,end)
    p=end

def words(p,n,chunk):
    a,b=chunks[chunk]
    require(n<=200000 and a<=p<=b and p+n*4<=b,"invalid list in "+chunk)
    return list(struct.unpack_from("<"+"I"*n,d,p))

def pointers(chunk,offset=0):
    a,b=chunks[chunk]
    start=a+offset
    items=words(start+4,u32(start),chunk)
    require(all(start+4+len(items)*4<=x<b for x in items),"bad pointers "+chunk)
    return items

def name_at(p):
    a,b=chunks["STRG"]
    require(a+4<=p<b,"string pointer outside STRG")
    n=u32(p-4)
    require(0<n<=512 and p+n<b and d[p+n]==0,"invalid resource string")
    return d[p:p+n].decode("utf-8")

sprites=pointers("SPRT")
names=[name_at(u32(p)) for p in sprites]
pages=pointers("TXTR")
items=pointers("TPAG")
print("RESOURCE COUNTS",json.dumps({"sprites":len(sprites),"texture_pages":len(pages),"texture_page_items":len(items),"code_entries":u32(chunks["CODE"][0]),"texture_chunk_bytes":chunks["TXTR"][1]-chunks["TXTR"][0]}))
a,b=chunks["TGIN"]
require(u32(a)==1,"unknown TGIN version")
groups=pointers("TGIN",4)
require(groups==sorted(set(groups)),"group pointers not sorted")
def resource_list(ptr,limit,start,end):
    require(start<=ptr<end and ptr+4<=end,"list pointer outside group")
    n=u32(ptr)
    require(ptr+4+4*n<=end,"group list exceeds record")
    values=words(ptr+4,n,"TGIN")
    require(all(x<limit for x in values),"resource id out of range")
    return values,ptr+4+4*n

def parse_layout(extra,num_lists):
    result=[]
    limits=[len(pages),len(sprites)]
    if num_lists==5:limits.append(len(sprites))
    limits.extend([len(pointers("FONT")),len(pointers("BGND"))])
    for i,p in enumerate(groups):
        end=groups[i+1] if i+1<len(groups) else b
        label=name_at(u32(p))
        if extra:
            # directory and extension are string pointers; load type is a small enum
            require(u32(p+12)<=2,"unknown group load type")
        start=p+4+extra
        ptrs=words(start,num_lists,"TGIN")
        cursor=start+num_lists*4
        arrays=[]
        for ptr,limit in zip(ptrs,limits):
            require(ptr==cursor,"non-contiguous group list")
            values,cursor=resource_list(ptr,limit,cursor,end)
            arrays.append(values)
        require(0<=end-cursor<=15 and not any(d[cursor:end]),"unknown group padding")
        result.append((label,arrays[0],arrays[1]))
    return result

valid=[]
for extra,n in ((0,5),(12,5),(12,4),(0,4)):
    try:valid.append((extra,n,parse_layout(extra,n)))
    except (ValueError,UnicodeError,struct.error):pass
require(len(valid)==1,"TGIN layout not uniquely validated; do not patch")
extra,n,result=valid[0]
print("VALIDATED TGIN LAYOUT",extra,n)
target_names={"default","dynamic_grass","dynamic_props","dynamic_trees"}
for label,pg,sp in result:
    if label.lower() in target_names:
        print("GROUP",json.dumps({"name":label,"pages":pg,"sprite_count":len(sp),"s_tree5":"s_tree5" in [names[i] for i in sp]}))
        if label.lower()=="dynamic_grass":
            print("GRASS MEMBERS",json.dumps([names[i] for i in sp]))
target=[i for i,n in enumerate(names) if n.lower()=="s_tree5"]
print("TARGET SPRITE",json.dumps([{"id":i,"name":names[i],"groups":[label for label,pg,sp in result if i in sp]} for i in target]))
# Physical TPAG references are candidates only, not verified frame lists.
# Record boundaries are validated; matching known pointers is useful for the next audit.
known=set(items)
for i in target:
    p=sprites[i];end=sprites[i+1] if i+1<len(sprites) else chunks["SPRT"][1]
    require(p<end and end-p<=4*1024*1024,"unexpected sprite record")
    candidates=[]
    for q in range(p,end-3,4):
        v=u32(q)
        if v in known:
            # TPAG record has ten 16-bit fields followed by the page ID.
            a,b=chunks["TPAG"]
            if a<=v and v+22<=b:
                page=struct.unpack_from("<H",d,v+20)[0]
                if page<len(pages):
                    candidates.append({"record_offset":q-p,"page_item_id":items.index(v),"page_id":page})
    print("TARGET PAGE POINTER CANDIDATES",json.dumps(candidates[:60]))
print("AUDIT COMPLETE: no game assets or code modified")
