#!/usr/bin/env bash
set -euo pipefail
adb install -r LocalPort.apk
pkg=app.localport.loader
adb shell am start -W -n "$pkg/.LibraryActivity"
dump_ui() {
    adb shell uiautomator dump /data/local/tmp/localport-ui.xml >/dev/null
    adb exec-out cat /data/local/tmp/localport-ui.xml > /tmp/localport-ui.xml
}
dump_ui
python3 - <<'PY'
import xml.etree.ElementTree as ET
nodes=ET.parse('/tmp/localport-ui.xml').findall('.//node')
labels={n.get('text') for n in nodes}
for text in ['LocalPort','Principal','Importar carpeta','Importar ZIP','Descargar con Steam Guard']:
    assert text in labels,(text,labels)
PY
# Launch a real SAF chooser and return, exercising the same UI as a phone.
coords=$(python3 - <<'PY'
import xml.etree.ElementTree as ET,re
n=next(x for x in ET.parse('/tmp/localport-ui.xml').findall('.//node') if x.get('text')=='Importar ZIP')
a,b,c,d=map(int,re.findall(r'\d+',n.get('bounds')));print((a+c)//2,(b+d)//2)
PY
)
adb shell input tap $coords
sleep 2
adb shell dumpsys activity activities | grep -Ei 'mResumedActivity|topResumedActivity' | grep -Ei 'documentsui|documents'
adb shell input keyevent KEYCODE_BACK
dump_ui
grep -q 'Importar carpeta' /tmp/localport-ui.xml
# Probe the authorized sign-in route up to the QR prompt, without an account or token.
coords=$(python3 - <<'PY'
import xml.etree.ElementTree as ET,re
n=next(x for x in ET.parse('/tmp/localport-ui.xml').findall('.//node') if x.get('text')=='Descargar con Steam Guard')
a,b,c,d=map(int,re.findall(r'\d+',n.get('bounds')));print((a+c)//2,(b+d)//2)
PY
)
adb shell input tap $coords
for step in $(seq 1 12); do
    sleep 2
    dump_ui
    if grep -q 'QR para autorizar' /tmp/localport-ui.xml; then
        echo 'Steam Guard QR rendered in Android'
        break
    fi
    if grep -Eq 'No se pudo completar|Se cortó la conexión|Steam rechazó|dejó de responder' /tmp/localport-ui.xml; then
        python3 -c "import xml.etree.ElementTree as E; print('Estado de Steam:', [n.get('text') for n in E.parse('/tmp/localport-ui.xml').findall('.//node') if (n.get('text') or '').startswith(('No se pudo','Se cortó','Steam rechazó','Steam dejó'))])"
        break
    fi
done
adb shell am force-stop "$pkg"
