import json,io,os,subprocess
EXE=r"E:\rust-target\debug\gitrune-desktop.exe"
BASE=r"C:\Users\heoo0124\AppData\Local\Temp\v5h5lead"
DEMO=os.path.join(BASE,"shop-h5l")
env=dict(os.environ); env["GITRUNE_VERSION"]="0.5.0-alpha1"
def snap(steps,at,rec,tag):
    os.makedirs(rec,exist_ok=True)
    e=dict(env); e["GITRUNE_RECENTS_DIR"]=rec
    sp=os.path.join(BASE,tag+".json"); tp=os.path.join(BASE,tag+".tree.json")
    json.dump(steps, io.open(sp,"w",encoding="utf-8"))
    p=subprocess.Popen([EXE,"--open",DEMO,"--size","1440x900","--script",sp,"--tree",tp,"--at",str(at)],stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=e)
    out,err=p.communicate(timeout=150)
    subprocess.call(["taskkill","/F","/PID",str(p.pid)],stderr=subprocess.DEVNULL)
    t=(err or b"").decode("utf-8","replace")
    bad=[l for l in t.splitlines() if "script:" in l or "panic" in l]
    d=None
    if os.path.exists(tp):
        d={str(x.get("key")) for x in json.load(io.open(tp,encoding="utf-8-sig"))["elements"] if x.get("key")}
    return p.returncode,bad,d
# fresh recents, open git, open options, open resize submenu, DUMP (no row taps)
rc,bad,keys=snap([
 {"t":2.6,"type":"tap","key":"stripe-button-git","wait_s":1.6},
 {"t":4.6,"type":"tap","key":"tw-git-options","wait_s":1.2},
 {"t":6.2,"type":"tap","key":"tw-git-opt-resize","wait_s":2.2},
],10,os.path.join(BASE,"recX"),"x")
print("rc=",rc,"bad=",bad)
if keys: print("resize-ish keys:",sorted(k for k in keys if "resize" in k)[:8])
