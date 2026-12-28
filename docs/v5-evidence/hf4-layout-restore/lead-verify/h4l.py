import json,io,os,subprocess
EXE=r"E:\rust-target\debug\gitrune-desktop.exe"
SRC=r"C:\Users\heoo0124\AppData\Local\Temp\v5demo\shop"
BASE=r"C:\Users\heoo0124\AppData\Local\Temp\v5h4lead"
DEMO=os.path.join(BASE,"shop-h4l")
if not os.path.exists(DEMO):
    import shutil; shutil.copytree(SRC,DEMO)
rec=os.path.join(BASE,"rec"); os.makedirs(rec,exist_ok=True)
env=dict(os.environ); env["GITRUNE_VERSION"]="0.5.0-alpha1"; env["GITRUNE_RECENTS_DIR"]=rec
def dump(steps,at,sp,tp):
    json.dump(steps, io.open(sp,"w",encoding="utf-8"))
    p=subprocess.Popen([EXE,"--open",DEMO,"--size","1440x900","--script",sp,"--tree",tp,"--at",str(at)],stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env)
    out,err=p.communicate(timeout=150)
    subprocess.call(["taskkill","/F","/PID",str(p.pid)],stderr=subprocess.DEVNULL)
    return p.returncode,(err or b"").decode("utf-8","replace")
def rect(tp,key):
    d=json.load(io.open(tp,encoding="utf-8-sig"))
    return next((e.get("rect") for e in d["elements"] if e.get("key")==key), None)
# A: mid drag 240->360 (x=283)
rc,e=dump([{"t":4.0,"type":"drag","x":283.0,"y":450.0,"dx":120.0,"dy":0.0,"dur":0.6,"wait_s":2.0}],11,
      os.path.join(BASE,"a.json"),os.path.join(BASE,"a.tree.json"))
wa=rect(os.path.join(BASE,"a.tree.json"),"toolwindow-project")
# find layout json
lf=[f for f in os.listdir(rec) if f.startswith("layout.")]
print("A rc=",rc,"tw=",wa,"layout files:",lf)
if lf: print("   sizes.left=",json.load(io.open(os.path.join(rec,lf[0]),encoding="utf-8")).get("sizes",{}).get("left"))
# B: fresh process same recents dir → expect 360
os.makedirs(os.path.join(BASE,"recB"),exist_ok=True)
env["GITRUNE_RECENTS_DIR"]=os.path.join(BASE,"recB")
import shutil
for f in os.listdir(rec):
    shutil.copy2(os.path.join(rec,f),os.path.join(BASE,"recB",f))
rc,e=dump([],9,os.path.join(BASE,"b.json"),os.path.join(BASE,"b.tree.json")) if False else (0,"")
tpB=os.path.join(BASE,"b.tree.json")
p=subprocess.Popen([EXE,"--open",DEMO,"--size","1440x900","--tree",tpB,"--at","9"],stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env)
p.communicate(timeout=150)
subprocess.call(["taskkill","/F","/PID",str(p.pid)],stderr=subprocess.DEVNULL)
wb=rect(tpB,"toolwindow-project")
print("B fresh-proc restored tw=",wb)
print("VERDICT:", "E1 PASS (360 restored)" if (wa and wa[2]==360 and wb and wb[2]==360) else "PROBLEM "+str((wa,wb)))
