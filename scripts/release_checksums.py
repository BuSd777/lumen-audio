"""Create a deterministic checksum list after both platform builds succeed."""
import hashlib
from pathlib import Path
import sys

root = Path(sys.argv[1])
files = sorted(path for path in root.iterdir() if path.is_file() and path.name != "SHA256SUMS.txt")
required = ("portable.zip", ".exe", ".msi", ".dmg", ".app.zip")
for suffix in required:
    if not any(path.name.endswith(suffix) for path in files):
        raise SystemExit(f"Missing release package: {suffix}")
lines = []
for path in files:
    with path.open("rb") as source:
        lines.append(f"{hashlib.file_digest(source, 'sha256').hexdigest()}  {path.name}\n")
(root / "SHA256SUMS.txt").write_text("".join(lines), encoding="utf-8")
