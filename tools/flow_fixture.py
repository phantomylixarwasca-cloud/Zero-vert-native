"""Run stream/compatibility regression checks using generated inputs only."""
import pathlib
import subprocess
import sys
import tempfile
root=pathlib.Path(__file__).resolve().parents[1]
package=root/'app/src/main/java/app/localport/loader'
with tempfile.TemporaryDirectory() as d:
    files=[package/(s+'.java') for s in ('FilesIO','Delta','Source','Content','MobileProfiles','SaveArchive')]
    subprocess.run(['javac','-d',d,*files,root/'tools/tests/FlowFixture.java'],check=True)
    subprocess.run(['java','-cp',d,'app.localport.loader.FlowFixture',d],check=True)
