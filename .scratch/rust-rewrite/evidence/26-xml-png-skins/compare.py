"""Compare renderer frames against an independent literal GDI+ reference, then show owned pixels only."""
import json
import sys
from pathlib import Path
from PIL import Image

root = Path(sys.argv[1])
records = []
for metadata in sorted(root.glob("*.json")):
    info = json.loads(metadata.read_text(encoding="utf-8"))
    if not isinstance(info, dict) or "width" not in info:
        continue
    name = metadata.stem
    actual = (root / f"{name}.bgra").read_bytes()
    reference = (root / f"{name}.reference.bgra").read_bytes()
    different = sum(actual[i:i+4] != reference[i:i+4] for i in range(0, len(actual), 4))
    records.append({"case": name, "width": info["width"], "height": info["height"], "pixels": len(actual)//4,
                    "different_pixels": different, "max_channel_difference": max(abs(a-b) for a,b in zip(actual,reference))})
    for suffix, raw in [("actual",actual),("reference",reference)]:
        # Checkerboard preview is computed directly from premultiplied BGRA, never from desktop pixels.
        display = bytearray()
        for i in range(0,len(raw),4):
            x,y=(i//4)%info["width"],(i//4)//info["width"]
            bg=232 if (x//8+y//8)%2 else 192
            blue,green,red,alpha=raw[i:i+4]
            display.extend(min(255,c+(bg*(255-alpha)+127)//255) for c in (red,green,blue))
        Image.frombytes("RGB",(info["width"],info["height"]),bytes(display)).save(root/f"{name}.{suffix}.png")
(root/"comparison.json").write_text(json.dumps(records,ensure_ascii=False,indent=2),encoding="utf-8")
print(json.dumps(records,ensure_ascii=False,indent=2))
assert all(r["different_pixels"]==0 for r in records), "renderer differs from literal baseline"
