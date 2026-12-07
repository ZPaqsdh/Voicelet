import json
import sys

p = sys.argv[1]
try:
    with open(p, encoding="utf-8-sig") as f:
        d = json.load(f)
except Exception:
    with open(p + ".bak", encoding="utf-8-sig") as f:
        d = json.load(f)
s = d.setdefault("settings", {})
s["desktop_bar"] = True
s["desktop_preview"] = False
s["out"] = "type"
s["orb"] = False
if len(sys.argv) > 2 and sys.argv[2]:
    s["dev"] = sys.argv[2]
with open(p, "w", encoding="utf-8") as f:
    json.dump(d, f, ensure_ascii=False, indent=2)
print("bar-ux config:", s.get("desktop_bar"), s.get("desktop_preview"), s.get("out"), s.get("dev"))
