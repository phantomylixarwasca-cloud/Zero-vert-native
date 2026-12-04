"""Check exact builtin-name tokens in the pinned native runner (necessary, not sufficient)."""
import sys
from pathlib import Path
from hashlib import sha256
data = Path(sys.argv[1]).read_bytes()
assert sha256(data).hexdigest() == "51c40590fb7c6482c7f41dbedde445c0d7a6e65f95aa6458fa0aabfaf6933241"
for name in ("vertex_submit", "vertex_submit_ext", "vertex_get_number", "vertex_create_buffer", "vertex_freeze", "vertex_delete_buffer"):
    found = (b"\x00" + name.encode() + b"\x00") in data
    print("RUNNER_NAME_TOKEN", name, found)
# Do not re-enable the crashed API, even if a string exists.
# Grass count must be proven available by original GML usage as well;
# the recovery build deliberately uses the original draw path until then.
