import json,io,os,subprocess
EXE=r"E:\rust-target\debug\gitrune-desktop.exe"
DEMO=r"C:\Users\heoo0124\AppData\Local\Temp\v5demo\shop-h3b"
BASE=r"C:\Users\heoo0124\AppData\Local\Temp\v5h3blead"
def dump(tag, steps, at, extra=None):
    rec=os.path.join(BASE,"rec-"+tag); os.makedirs(rec,exist_ok=True)
    env=dict(os.environ); env["GITRUNE_VERSION"]="0.5.0-alpha1"; env["GITRUNE_RECENTS_DIR"]=rec
    sp=os.path.join(BASE,tag+".script.json"); tp=os.path.join(BASE,tag+".tree.json")
    json.dump(steps, io.open(sp,"w",encoding="utf-8"))
    args=[EXE,"--open",DEMO,"--size","1440x900","--script",sp,"--tree",tp,"--at",str(at)]+(extra or [])
    p=subprocess.Popen(args,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env)
    out,err=p.communicate(timeout=150)
    subprocess.call(["taskkill","/F","/PID",str(p.pid)],stderr=subprocess.DEVNULL)
    return p.returncode, tp, (err or b"").decode("utf-8","replace")
def find(tp,*pats):
    d=json.load(io.open(tp,encoding="utf-8-sig"))
    ks=[str(e.get("key")) for e in d["elements"] if e.get("key")]
    return {p: [k for k in ks if p in k][:4] for p in pats}
rc,tp,err=dump("pop",[{"t":4.5,"type":"tap","key":"branch-widget-button","wait_s":2.2}],10)
print("rc=",rc)
r=find(tp,"branch-search","branch-group","branch-row","branch-folder","gear")
print({k:v for k,v in r.items() if v})
d=json.load(io.open(tp,encoding="utf-8-sig"))
txts=[e["text"] for e in d["elements"] if e.get("text")]
print("group headers:",[t for t in txts if t in ("Recent","Local","Remote","Tags")])
print("placeholder-ish:",[t for t in txts if "Search branches" in str(t)][:2])
print("branches visible:",[t for t in txts if t in ("feat/login","feat/ui","fix/crash","dev","main","v1.0","v2.0")])
