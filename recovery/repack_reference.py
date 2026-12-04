from pathlib import Path
import argparse, hashlib, zipfile, copy
parser = argparse.ArgumentParser()
parser.add_argument("--mobile-performance", action="store_true")
parser.add_argument("--engine-grid", action="store_true")
options = parser.parse_args()
old=Path("reference.apk")
rebuilt=Path("rebuilt.apk")
out=Path("unsigned.apk")
def sig(name):
    return name.upper().startswith("META-INF/") and name.upper().endswith((".RSA",".DSA",".EC",".SF","MANIFEST.MF"))
with zipfile.ZipFile(old) as src, zipfile.ZipFile(rebuilt) as new, zipfile.ZipFile(out,"w",allowZip64=False) as dst:
    assert len(src.namelist())==len(set(src.namelist()))
    assert "classes2.dex" in src.namelist() and "classes2.dex" in new.namelist()
    replacements = {}
    if options.mobile_performance:
        from mobile_profiles import edition_files
        replacements = edition_files(src)
    if options.engine_grid:
        assert options.mobile_performance
        patched = Path('render-fixed.droid').read_bytes()
        assert patched[:4] == b'FORM' and patched != src.read('assets/game.droid')
        replacements['assets/game.droid'] = patched
    for item in src.infolist():
        if sig(item.filename):continue
        if item.filename in replacements:
            dst.writestr(copy.copy(item), replacements[item.filename])
            continue
        # ZipFile.open(..., "w") mutates ZipInfo offsets and metadata. Never pass the source object.
        with (new if item.filename=="classes2.dex" else src).open(item.filename) as r:
            with dst.open(copy.copy(item),"w") as w:
                while chunk:=r.read(1024*1024):w.write(chunk)
    meter=Path("libzs_frame_meter.so")
    if meter.is_file():
        dst.write(meter,"lib/arm64-v8a/libzs_frame_meter.so",compress_type=zipfile.ZIP_STORED)
def digest(z,n):
    with z.open(n) as f:return hashlib.file_digest(f,"sha256").hexdigest()
with zipfile.ZipFile(old) as src,zipfile.ZipFile(out) as dst:
    expected={n for n in src.namelist() if not sig(n)}
    additions={"lib/arm64-v8a/libzs_frame_meter.so"} if meter.is_file() else set()
    assert set(dst.namelist())==expected|additions
    if additions:
        assert digest(dst,"lib/arm64-v8a/libzs_frame_meter.so")==hashlib.sha256(meter.read_bytes()).hexdigest()
    for name, contents in replacements.items():
        assert dst.read(name) == contents, name
    for name in expected-{"classes2.dex"}-replacements.keys():
        assert digest(src,name)==digest(dst,name),name
    for name in ("assets/game.droid","lib/arm64-v8a/libyoyo.so","classes.dex"):
        print("Patched:" if name in replacements else "Preserved:",name,digest(dst,name))
    print("Reassembled custom DEX:",digest(dst,"classes2.dex"))
    assert dst.testzip() is None

