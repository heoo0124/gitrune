import json,io,os,subprocess,shutil
EXE=r"E:\rust-target\debug\gitrune-desktop.exe"
SRC=r"C:\Users\heoo0124\AppData\Local\Temp\v5demo\shop"
BASE=r"C:\Users\heoo0124\AppData\Local\Temp\v5h5lead"
DEMO=os.path.join(BASE,"shop-h5l")
if not os.path.exists(DEMO): shutil.copytree(SRC,DEMO)
env=dict(os.environ); env["GITRUNE_VERSION"]="0.5.0-alpha1"
def run(steps,at,extra=None,rec=None):
    rec=rec or os.path.join(BASE,"rec"); os.makedirs(rec,exist_ok=True)
    e=dict(env); e["GITRUNE_RECENTS_DIR"]=rec
    sp=os.path.join(BASE,"s.json"); tp=os.path.join(BASE,"t.tree.json")
    json.dump(steps, io.open(sp,"w",encoding="utf-8"))
    args=[EXE,"--open",DEMO,"--size","1440x900","--script",sp,"--tree",tp,"--at",str(at)]+(extra or [])
    p=subprocess.Popen(args,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=e)
    out,err=p.communicate(timeout=150)
    subprocess.call(["taskkill","/F","/PID",str(p.pid)],stderr=subprocess.DEVNULL)
    return p.returncode,tp,(err or b"").decode("utf-8","replace")
def els(tp):
    d=json.load(io.open(tp,encoding="utf-8-sig"))
    return {str(e.get("key")):e for e in d["elements"] if e.get("key")}
def twrect(tp): 
    e=els(tp).get("toolwindow-git"); return e["rect"] if e else None
# 1) open git bottom, open options, tap Resize parent, tap Resize Up twice => +80 on bottom height
rc,tp,err=run([
 {"t":4.0,"type":"tap","key":"stripe-button-git","wait_s":2.2},
 {"t":6.6,"type":"tap","key":"tw-git-options","wait_s":1.4},
 {"t":8.4,"type":"tap","key":"tw-git-opt-resize","wait_s":1.4},
 {"t":10.2,"type":"tap","key":"tw-git-opt-resize-up","wait_s":1.4},
 {"t":12.0,"type":"tap","key":"tw-git-opt-resize-up","wait_s":2.0},
],16)
E=els(tp); h=twrect(tp)
rows=[k for k in E if "opt-resize" in k]
print("menu-route rc=",rc,"resize keys:",rows)
print("git rect after 2x Resize Up:",h)
ok1 = h and abs(h[3]-360)<2
# 2) fresh recents, chord-dispatch once via evidence-action => +40 from 280
rc2,tp2,err2=run([],10,extra=["--evidence-action","toolwindow.resizeUp"],rec=os.path.join(BASE,"rec2"))
h2=twrect(tp2)
print("chord rc=",rc2,"git rect:",h2)
ok2 = h2 and abs(h2[3]-320)<2
print("VERDICT:", "HF5 PASS (row x2=+80 ->360 ; chord x1=+40 ->320)" if (ok1 and ok2) else "PROBLEM "+str((h,h2)))
