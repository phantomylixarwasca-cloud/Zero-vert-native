from pathlib import Path
import hashlib, zipfile, json, struct
p=Path("reference.apk")
out=Path("recovery-report");out.mkdir(exist_ok=True)
with zipfile.ZipFile(p) as z:
    names=z.infolist()
    if len(names)>100000 or sum(n.file_size for n in names)>12*1024**3:
        raise SystemExit("APK archive exceeds analysis limits")
    print("APK SHA256:",hashlib.file_digest(p.open("rb"),"sha256").hexdigest())
    inventory=[{"path":n.filename,"size":n.file_size,"compressed":n.compress_size} for n in names]
    (out/"inventory.json").write_text(json.dumps(inventory,indent=2))
    for n in names:
        if n.filename.startswith("lib/") or n.filename in ("assets/game.droid","assets/data.win","assets/game.unx","AndroidManifest.xml") or ("/" not in n.filename and n.filename.endswith(".dex")):
            h=hashlib.sha256()
            with z.open(n) as s:
                for chunk in iter(lambda:s.read(1024*1024),b""):h.update(chunk)
            print(n.filename,n.file_size,h.hexdigest())
            if n.filename.startswith("assets/"):
                with z.open(n) as s:
                    header=s.read(12)
                    print("Game data header:",header.hex())
    for n in names:
        if n.filename.lower() in ("assets/options.ini","assets/runner.ini") and n.file_size<65536:
            (out/Path(n.filename).name).write_bytes(z.read(n))


# Read only format metadata; no executable game code is loaded or run.
with zipfile.ZipFile(p) as z:
    for name in ("assets/game.droid","assets/data.win","assets/game.unx"):
        if name not in z.namelist(): continue
        with z.open(name) as stream:
            total=z.getinfo(name).file_size
            header=stream.read(8)
            if len(header)!=8 or header[:4]!=b"FORM":
                print("RUNNER FORMAT: unrecognized FORM header");continue
            end=min(total,8+struct.unpack_from("<I",header,4)[0])
            pos=8
            report={"file":name,"form_bytes":end,"chunks":{}}
            while pos+8<=end:
                stream.seek(pos)
                h=stream.read(8)
                tag=h[:4].decode("ascii",errors="replace")
                size=struct.unpack_from("<I",h,4)[0]
                if pos+8+size>end: 
                    report["invalid_chunk"]=tag;break
                report["chunks"][tag]=size
                if tag=="GEN8" and size>=60:
                    data=stream.read(60)
                    report["bytecode_version"]=data[1]
                    report["declared_engine_version"]=list(struct.unpack_from("<IIII",data,44))
                if tag=="CODE" and size>=4:
                    report["code_entries"]=struct.unpack("<I",stream.read(4))[0]
                pos+=8+size
            report["vm_candidate"]=bool(report.get("code_entries",0)>0 and report.get("bytecode_version") in (15,16,17))
            print("RUNNER FORMAT:",json.dumps(report,sort_keys=True))
            (out/"runner-format.json").write_text(json.dumps(report,indent=2))
