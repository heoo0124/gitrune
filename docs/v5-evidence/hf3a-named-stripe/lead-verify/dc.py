import json,io,os,subprocess
EXE=r"E:\rust-target\debug\gitrune-desktop.exe"
DEMO=r"C:\Users\heoo0124\AppData\Local\Temp\v5demo\shop"
BASE=r"C:\Users\heoo0124\AppData\Local\Temp\v5h3alead2"
def dump(tag, steps, at):
    rec=os.path.join(BASE,"rec-"+tag); os.makedirs(rec,exist_ok=True)
    env=dict(os.environ); env["GITRUNE_VERSION"]="0.5.0-alpha1"; env["GITRUNE_RECENTS_DIR"]=rec
    sp=os.path.join(BASE,tag+".script.json"); tp=os.path.join(BASE,tag+".tree.json")
    json.dump(steps, io.open(sp,"w",encoding="utf-8"))
    p=subprocess.Popen([EXE,"--open",DEMO,"--size","1440x900","--script",sp,"--tree",tp,"--at",str(at)],stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env)
    out,err=p.communicate(timeout=150)
    subprocess.call(["taskkill","/F","/PID",str(p.pid)],stderr=subprocess.DEVNULL)
    return p.returncode, tp, (err or b"").decode("utf-8","replace")
def rect(tp,*keys):
    d=json.load(io.open(tp,encoding="utf-8-sig"))
    return {k:next((e.get("rect") for e in d["elements"] if e.get("key")==k), None) for k in keys}
# step 1: dbl-click -> collapse, dump
rc,tp1,e1=dump("dc1",[{"t":4.0,"type":"double-click","x":283.0,"y":450.0,"wait_s":2.0}],10)
r1=rect(tp1,"toolwindow-project","gap-left")
# step 2: continue same process: dbl-click key gap-left -> restore; separate run with two steps
rc,tp2,e2=dump("dc2",[{"t":4.0,"type":"double-click","x":283.0,"y":450.0,"wait_s":1.5},{"t":7.0,"type":"double-click","key":"gap-left","wait_s":2.0}],12)
r2=rect(tp2,"toolwindow-project","gap-left")
print("dc1 (collapsed?) rc=",rc,"tw-proj=",r1["toolwindow-project"],"gap=",r1["gap-left"])
print("dc2 (restored?)  rc=",rc,"tw-proj=",r2["toolwindow-project"],"gap=",r2["gap-left"])
ok1 = r1["toolwindow-project"] is None
ok2 = r2["toolwindow-project"] and abs(r2["toolwindow-project"][2]-240)<2
print("VERDICT:", "PASS collapse+restore(240)" if (ok1 and ok2) else "PROBLEM ok1=%s ok2=%s"%(ok1,ok2))
