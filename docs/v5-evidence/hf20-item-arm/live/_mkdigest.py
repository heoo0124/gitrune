# hf20 archive-time converter: raw --tree dumps -> status-keyed compact digests (hf19 口径).
# Kept keys = the hf20 #5/.item-arm claim arms: gear-menu rows + keyed seps, recent-menu
# rows + keyed seps, the two trigger buttons, menu/scrim hosts, welcome-brand/gear hosts.
# Every digest carries _source_sha256/_source_bytes of the raw dump; _digest-manifest.json
# holds the full account (5 trees + 5 PNGs + exe mirrors + fixture files). Raw dumps and
# non-claim PNGs are deleted from the archive after conversion (sha stays in the manifest);
# the pixel-claim PNG n-gear.png is moved up to the archive root (判据 PNG, hf19 n-tc 同例).
import hashlib
import io
import json
import os
import re
import shutil
import sys

BASE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(BASE)  # hf20-item-arm/
PATTERNS = [
    re.compile(r"^gear-menu-"),
    re.compile(r"^recent-menu-0-"),
    re.compile(r"^recent-row-\d+-menu$"),
    re.compile(r"^welcome-gear$"),
    re.compile(r"^welcome-brand$"),
]
TAGS = ["n-gear", "n-gleave", "o-gear", "n-rec", "o-rec"]
KEEP_PNG = "n-gear.png"


def sha_of(path):
    h = hashlib.sha256()
    with io.open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def kept(key):
    return any(p.match(key) for p in PATTERNS)


manifest = {
    "digest_rule": (
        "every raw --tree dump -> status-keyed compact digest (kept keys = the hf20 .item-chain "
        "armed arms: gear-menu rows + gear-menu-sep-N keyed separators + menu/scrim hosts, "
        "recent-menu-0-* rows + recent-menu-0-sep-N, row triggers, welcome gear/brand hosts; each "
        "entry keeps fill+role+rect+focused+focusable, path tail kept for chain position), so the "
        "#d0dffe-armed vs #00000000-bare A/B, the single-arm (siblings bare), the leave-clears and "
        "the keyed-sep-preservation claims stay auditable. raw sha256+bytes recorded here; raw "
        "dumps stay in %TEMP%\\v5h20\\live\\ (rebuildable run products, forbidden in "
        "docs/v5-evidence per README). All 5 trees digested to hold the <3MB dir line — hf17a/hf19 "
        "口径, extended to all trees."
    ),
    "kept_keys_patterns": [p.pattern for p in PATTERNS],
    "trees": {},
    "exe_mirrors": {
        "before.exe": {
            "path": "%TEMP%\\v5h20\\before.exe",
            "bytes": 141527040,
            "mtime": "2026-12-30 23:03:22",
            "sha256": ("A69F050E9A8885CB47B23BA315DB14A68C29BAB921"
                       "BECEB10BFC5CCBD7137370"),
            "note": "canonical hf19 build = snapshot pre-edit; NOT archived (rebuildable); "
                    "sha line stored as-is at before.exe.sha256.txt (UTF-8-sig+CRLF, no re-encode)",
        },
        "post.debug.exe": {
            "path": "E:\\rust-target\\debug\\gitrune-desktop.exe",
            "bytes": 141549056,
            "mtime": "2026-12-31 00:24:35",
            "sha256": None,
            "note": "built this session (build.log); no sha mirror taken; NOT archived; "
                    "NO release build/swap in this wave (hf20 batches with next wave)",
        },
    },
    "pre_edit_snapshot": {},
    "fixture": {},
    "pngs": {},
}

for tag in TAGS:
    raw = os.path.join(BASE, tag + ".tree.json")
    d = json.load(io.open(raw, encoding="utf-8"))
    els = d["elements"]
    keys = {}
    kept_n = 0
    for e in els:
        k = e.get("key")
        if not k or not kept(k):
            continue
        keys[k] = {
            "rect": e["rect"],
            "fill": e["fill"],
            "role": e["role"],
            "focused": e["focused"],
            "focusable": e["focusable"],
            "path": e["path"].split("/")[-1],
        }
        kept_n += 1
    digest = {
        "_source": tag,
        "_source_bytes": os.path.getsize(raw),
        "_source_sha256": sha_of(raw),
        "_kept": kept_n,
        "_elements_total": len(els),
        "viewport": d["viewport"],
        "dark_system": d["dark_system"],
        "keys": keys,
    }
    out = os.path.join(BASE, tag + ".tree.digest.json")
    with io.open(out, "w", encoding="utf-8", newline="\n") as f:
        json.dump(digest, f, ensure_ascii=False, indent=1, sort_keys=False)
        f.write("\n")
    png = os.path.join(BASE, tag + ".png")
    png_rec = None
    if os.path.exists(png):
        png_rec = {
            "file": (KEEP_PNG if tag == "n-gear" else tag + ".png"),
            "bytes": os.path.getsize(png),
            "sha256": sha_of(png),
            "archived": tag == "n-gear",
            "pixel_claim": tag == "n-gear",
        }
        if tag == "n-gear":
            shutil.move(png, os.path.join(ROOT, KEEP_PNG))  # 判据图 -> archive root
        else:
            os.remove(png)  # bare pixel product, sha account only
    manifest["trees"][tag] = {
        "raw_bytes": os.path.getsize(raw),
        "raw_sha256": digest["_source_sha256"],
        "digest": tag + ".tree.digest.json",
        "digest_bytes": os.path.getsize(out),
        "kept": kept_n,
        "png": png_rec,
    }
    os.remove(raw)

for pngname in sorted(os.listdir(ROOT)):
    if pngname.endswith(".png") and pngname != KEEP_PNG:
        raise SystemExit("unexpected png at root: " + pngname)

for name in sorted(os.listdir(BASE)):
    m = re.match(r"^(n|o)-([a-z]+)\.(out|err)\.txt$", name)
    if m:
        manifest["trees"][m.group(1) + "-" + m.group(2)][m.group(3)] = {
            "file": "live/" + name,
            "bytes": os.path.getsize(os.path.join(BASE, name)),
            "sha256": sha_of(os.path.join(BASE, name)),
        }

for name in sorted(os.listdir(BASE)):
    if name.endswith(".script.json"):
        t = name[: -len(".script.json")]
        manifest["trees"][t]["script"] = "live/" + name

# rec-* isolation dirs: fixture small-sample, skip bulk (record every file sha)
fix = os.path.join(ROOT, "fixture")
for d_ in sorted(os.listdir(BASE)):
    p = os.path.join(BASE, d_)
    if not (os.path.isdir(p) and d_.startswith("rec-")):
        continue
    os.makedirs(os.path.join(fix, d_), exist_ok=True)
    for fn in sorted(os.listdir(p)):
        src = os.path.join(p, fn)
        dst = os.path.join(fix, d_, fn)
        shutil.copy2(src, dst)
        manifest["fixture"]["rec/" + d_ + "/" + fn] = {
            "bytes": os.path.getsize(dst),
            "sha256": sha_of(dst),
        }
    shutil.rmtree(p)

# pre-edit app.rs snapshot: skip bulk, sha account
pre = os.path.join(os.path.expandvars(r"%TEMP%"), "v5h20", "app.pre-edit.rs")
if os.path.exists(pre):
    manifest["pre_edit_snapshot"] = {
        "file": "%TEMP%\\v5h20\\app.pre-edit.rs",
        "bytes": os.path.getsize(pre),
        "sha256": sha_of(pre),
        "note": ("app.rs at HEAD 7dfa170 (= git show HEAD baseline, 867,077 B) captured before "
                 "edits; bulk copy NOT archived (git blob reproduces it byte-identical), sha "
                 "recorded at app.pre-edit.sha256.txt"),
    }

with io.open(os.path.join(BASE, "_digest-manifest.json"), "w", encoding="utf-8", newline="\n") as f:
    json.dump(manifest, f, ensure_ascii=False, indent=1)
    f.write("\n")

print("OK trees=", len(manifest["trees"]), "fixture=", len(manifest["fixture"]))
for t, v in manifest["trees"].items():
    print(" ", t, "kept", v["kept"], "digest", v["digest_bytes"], "png", v["png"])
