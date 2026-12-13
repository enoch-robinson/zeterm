"""Check release metadata without creating or pushing a tag (Python 3.11+)."""
import json
from pathlib import Path
import re
import sys
import tomllib

root = Path(__file__).resolve().parents[1]
app = root / "zeterm-nsh"
workspace = tomllib.loads((root / "Cargo.toml").read_text())["workspace"]["package"]
package = tomllib.loads((app / "Cargo.toml").read_text())["package"]
manifest = json.loads((app / "nsh.json").read_text())
version = workspace["version"]
if not re.fullmatch(r"(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}(?:-(?:alpha|beta|rc)\.[1-9][0-9]*)?", version):
    sys.exit("Expected X.Y.Z or X.Y.Z-{alpha,beta,rc}.N")
if package["version"] != version or manifest["version"] != version:
    sys.exit("Workspace, desktop package and nsh.json versions must match")
if sys.argv[1:] != [f"v{version}"]:
    sys.exit(f"Expected tag v{version}")
print(f"Zeterm {version}, build {manifest['build']}")
