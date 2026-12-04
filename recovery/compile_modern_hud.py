#!/usr/bin/env python3
"""Compile the current ModernHud.java and replace only its generated smali classes."""
import os
import re
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

decoded = Path(sys.argv[1])
root = decoded / "smali_classes2/com/zerosievert/test"
if not root.is_dir():
    raise SystemExit(f"Missing recovered smali directory: {root}")

here = Path(__file__).parent
work = Path("modern-hud-build")
shutil.rmtree(work, ignore_errors=True)
work.mkdir(parents=True)

sdk = Path(os.environ["ANDROID_HOME"])
androids = sorted(
    sdk.glob("platforms/android-*/android.jar"),
    key=lambda p: int(re.search(r"android-(\d+)", str(p))[1])
    if re.search(r"android-(\d+)", str(p)) else 0,
)
if not androids:
    subprocess.run(["sdkmanager", "platforms;android-35"], check=True)
    androids = [sdk / "platforms/android-35/android.jar"]
android = androids[-1]

# Compile-only stubs. The packaged APK supplies the actual runtime classes.
stub = work / "stubsrc"
stub.mkdir()
(stub / "ControlLayout.java").write_text("""package com.zerosievert.test;
import android.content.Context; import android.graphics.RectF;
public final class ControlLayout {
 public static final Definition[] DEFINITIONS=null; public final Placement[] items=null;
 public static class Definition { public String id; }
 public static class Placement { public float x,y,size,opacity; public boolean visible; }
 public ControlLayout(){}
 public static ControlLayout load(Context c){return null;} public void save(Context c){} public void reset(int i){}
 public RectF rawBounds(int i,float w,float h){return null;}
}""")
(stub / "PadPainter.java").write_text("""package com.zerosievert.test;
import android.graphics.Canvas;import android.graphics.RectF;
public final class PadPainter {public PadPainter(){} public void control(Canvas c,ControlLayout.Definition d,RectF r,float a,boolean b,float x,float y,boolean e){}}
""")
(stub / "ControllerBridge.java").write_text("""package com.zerosievert.test;
public final class ControllerBridge {public static void button(int key,boolean down){}}
""")
(stub / "TouchOverlay.java").write_text("""package com.zerosievert.test;
import android.content.Context; import android.view.View;
public final class TouchOverlay extends View {public TouchOverlay(Context c){super(c);} public void releaseAll(){}}
""")
(stub / "NativeInput.java").write_text("""package com.zerosievert.test;
final class NativeInput {static void move(float x,float y){} static void touch(int action,float x,float y){} static void mouse(int b,boolean d){} static void key(int k,boolean d){} static boolean ready(){return false;}}
""")

stubs = work / "stubs"
classes = work / "classes"
dex = work / "dex"
for path in (stubs, classes, dex):
    path.mkdir()

subprocess.run([
    "javac", "-source", "8", "-target", "8", "-cp", str(android),
    "-d", str(stubs), *map(str, stub.glob("*.java")),
], check=True)
subprocess.run([
    "javac", "-source", "8", "-target", "8",
    "-cp", str(android) + os.pathsep + str(stubs),
    "-d", str(classes), str(here / "ModernHud.java"),
], check=True)
d8 = sdk / "build-tools/35.0.0/d8"
subprocess.run([
    str(d8), "--min-api", "24", "--lib", str(android),
    "--classpath", str(stubs), "--output", str(dex),
    *map(str, classes.rglob("*.class")),
], check=True)

# Convert the generated DEX to smali and replace only ModernHud and its inner classes.
mini = work / "helper.apk"
with zipfile.ZipFile("reference.apk") as original, zipfile.ZipFile(mini, "w") as target:
    target.writestr("AndroidManifest.xml", original.read("AndroidManifest.xml"))
    target.write(dex / "classes.dex", "classes.dex")
subprocess.run([
    "java", "-jar", "apktool.jar", "d", "-r", "-f",
    "-o", str(work / "decoded"), str(mini),
], check=True)

generated = list((work / "decoded/smali/com/zerosievert/test").glob("ModernHud*.smali"))
if not generated:
    raise SystemExit("ModernHud compilation produced no smali classes")
for path in generated:
    shutil.copyfile(path, root / path.name)

print(f"Compiled ModernHud.java and replaced {len(generated)} generated smali classes.")
