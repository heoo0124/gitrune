# Archive finalizer for %TEMP%\v5jr2 -> docs/v5-evidence/journey-release-2 (in place).
# Digest rule (hf17a/hf19/hf22 precedent, 300KB line widened to ALL jr2 trees to hold the
# dir lean): every jr2 tree -> status-keyed digest; raw sha256+bytes in manifest; three
# representative full trees kept raw (<=300KB, hf15 full-archive style).
import hashlib
import json
import os
import shutil

BASE = os.path.join(os.environ["TEMP"], "v5jr2")
TREES = os.path.join(BASE, "trees")
PNGS = os.path.join(BASE, "pngs-claim")
LOGS = os.path.join(BASE, "logs")
ERRS = os.path.join(BASE, "err")
RECE = os.path.join(BASE, "rec-evidence")
for d in (TREES, PNGS, LOGS, ERRS, RECE):
    if not os.path.isdir(d):
        os.makedirs(d)


def sha256(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for c in iter(lambda: f.read(1 << 20), b""):
            h.update(c)
    return h.hexdigest()


def clip(s, n=200):
    s = str(s)
    return s if len(s) <= n else s[:n] + "\u2026"


KEEP_RAW = {"jr2.j1.tree.0.json", "jr2.j1.tree.json", "jr2.j8.tree.2.json"}
manifest = {"rule": "status-keyed digest (first-occurrence-wins, text/label clipped to 200); "
                    "raw deleted after digest; _source_sha256/_source_bytes per file; "
                    "3 representative full trees kept raw (see keep_raw)",
            "keep_raw": sorted(KEEP_RAW), "files": {}}

trees = sorted(f for f in os.listdir(BASE) if f.startswith("jr2.") and ".tree" in f
               and f.endswith(".json"))
for f in trees:
    p = os.path.join(BASE, f)
    raw_sha, raw_bytes = sha256(p), os.path.getsize(p)
    d = json.load(open(p, encoding="utf-8-sig"))
    els = d.get("elements", [])
    keys, seen = [], set()
    out = {}
    for e in els:
        k = str(e.get("key") or "")
        if not k:
            continue
        if k not in seen:
            seen.add(k)
            keys.append(k)
        if k in out:
            continue  # first occurrence wins
        fill = e.get("fill")
        rec = {}
        if e.get("text"):
            rec["text"] = clip(e["text"])
        if e.get("label"):
            rec["label"] = clip(e["label"])
        if fill and str(fill) != "#00000000":
            rec["fill"] = fill
        if e.get("color") and str(e["color"]) != "#00000000":
            rec["color"] = e["color"]
        if e.get("radius") not in (None, 0.0):
            rec["radius"] = e["radius"]
        if e.get("focused"):
            rec["focused"] = True
        ts = e.get("textStyle") or {}
        if ts.get("size"):
            rec["ts_size"] = ts.get("size")
        if e.get("rect"):
            rec["rect"] = [round(float(v), 2) for v in e["rect"]]
        if rec:
            out[k] = rec
    dig = {"_source": f, "_source_sha256": raw_sha, "_source_bytes": raw_bytes,
           "title": d.get("title"), "dark": d.get("dark_system"),
           "n_elements": len(els), "keys": keys, "els": out}
    dp = os.path.join(TREES, f.replace(".json", ".digest.json"))
    with open(dp, "w", newline="\n", encoding="utf-8") as fh:
        json.dump(dig, fh, ensure_ascii=False, separators=(",", ":"))
    manifest["files"][f] = {"sha256": raw_sha, "bytes": raw_bytes,
                            "digest": "trees/" + os.path.basename(dp),
                            "kept_raw": f in KEEP_RAW}
    if f not in KEEP_RAW:
        os.remove(p)
with open(os.path.join(TREES, "_digest-manifest.json"), "w", newline="\n",
          encoding="utf-8") as fh:
    json.dump(manifest, fh, ensure_ascii=False, indent=1)

# claim PNGs -> pngs-claim/ with sha manifest
pmanifest = {}
for f in sorted(os.listdir(BASE)):
    if not f.endswith(".png"):
        continue
    p = os.path.join(BASE, f)
    e = {"sha256": sha256(p), "bytes": os.path.getsize(p)}
    if f.startswith("jr2."):
        shutil.move(p, os.path.join(PNGS, f))
        e["archived"] = "pngs-claim/" + f
    else:
        e["archived"] = None  # probe/practice PNGs: sha账 only, superseded by jr2 arms
    pmanifest[f] = e
with open(os.path.join(PNGS, "_png-manifest.json"), "w", newline="\n", encoding="utf-8") as fh:
    json.dump(pmanifest, fh, ensure_ascii=False, indent=1)

# logs / err / scripts / rec evidence
for f in ("jr2-run.log", "jr2-run2.log", "jr2-run3.log", "practice1.log", "probe2.log",
          "probe2b.log", "probe3.log", "jr2p.j5.err.txt", "jr2p-results.json"):
    p = os.path.join(BASE, f)
    if os.path.exists(p):
        shutil.copy2(p, os.path.join(LOGS, f))
os.rename(os.path.join(LOGS, "jr2p-results.json"), os.path.join(LOGS, "practice-jr2p-results.json")) \
    if os.path.exists(os.path.join(LOGS, "jr2p-results.json")) else None
n = 0
for f in sorted(os.listdir(BASE)):
    if f.startswith("jr2.") and f.endswith(".err.txt"):
        shutil.move(os.path.join(BASE, f), os.path.join(ERRS, f))
        n += 1
for f in sorted(os.listdir(BASE)):
    if f.startswith("jr2.") and f.endswith(".script.json"):
        shutil.move(os.path.join(BASE, f), os.path.join(ERRS, f))
for f in ("notifications.json", "commit-panel.json", "settings.toml", "recent.json"):
    p = os.path.join(BASE, "rec", f)
    if os.path.exists(p):
        shutil.copy2(p, os.path.join(RECE, f))

# prune superseded/probe artifacts
drop = 0
for f in sorted(os.listdir(BASE)):
    p = os.path.join(BASE, f)
    if os.path.isdir(p) and f in ("repo", "__pycache__", "rec", "rec-x1"):
        shutil.rmtree(p, ignore_errors=True)
        drop += 1
    elif os.path.isfile(p) and (
            f.startswith(("pr.", "pb.", "pc.", "probe.", "p1.", "p2.", "pg.", "po.",
                          "wA.", "wB.", "x1.", "x2.", "x3.", "x4.", "jr2p."))):
        os.remove(p)
        drop += 1
    elif os.path.isfile(p) and f == "rel.exe":
        os.remove(p)  # 71MB copy of canonical; full sha256 in jr2-results.json["exe"]
        drop += 1
print("digests=%d err/scripts moved=%d dropped=%d" % (len(trees), n, drop))
tot = sum(os.path.getsize(os.path.join(r, x)) for r, _, fs in os.walk(BASE) for x in fs)
print("archive bytes now %d (%.1f MB), files=%d" % (
    tot, tot / 1048576.0, sum(len(fs) for _, _, fs in os.walk(BASE))))
