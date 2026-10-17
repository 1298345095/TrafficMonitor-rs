"""Encode only the verified owned-window crop bytes from the authorized one-shot probe."""
import json
import sys
from pathlib import Path
from PIL import Image
root=Path(sys.argv[1])
for record in json.loads((root/"compositing.json").read_text(encoding="utf-8")):
    if not record["owned"]:
        continue
    image=Image.frombytes("RGB",(record["width"],record["height"]),(root/(record["case"]+".bgra")).read_bytes(),"raw","BGRX")
    image.save(root/(record["case"]+".png"))
