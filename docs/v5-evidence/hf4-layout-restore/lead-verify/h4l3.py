import json,io,os,subprocess,shutil
EXE=r"E:\rust-target\debug\gitrune-desktop.exe"
BASE=r"C:\Users\heoo0124\AppData\Local\Temp\v5h4lead"
DEMO=os.path.join(BASE,"shop-h4l")
recB=os.path.join(BASE,"recB")
env=dict(os.environ); env["GITRUNE_VERSION"]="0.5.0-alpha1"
def run(steps,at,tag,src):
    rec=os.path.join(BASE,tag+"-rec"); os.makedirs(rec,exist_ok=True)
    for f in os.listdir(src): shutil.copy2(os.path.join(src,f),os.path.join(rec,f))
    e=dict(env); e["GITRUNE_RECENTS_DIR"]=rec
    sp=os.path.join(BASE,tag+".json"); tp=os.path.join(BASE,tag+".tree.json")
    json.dump(steps, io.open(sp,"w",encoding="utf-8"))
    p=subprocess.Popen([EXE,"--open",DEMO,"--size","1440x900","--script",sp,"--tree",tp,"--at",str(at)],stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=e)
    p.communicate(timeout=150)
    subprocess.call(["taskkill","/F","/PID",str(p.pid)],stderr=subprocess.DEVNULL)
    return p.returncode,tp,rec
def rect(tp,key):
    d=json.load(io.open(tp,encoding="utf-8-sig"))
    return next((e.get("rect") for e in d["elements"] if e.get("key")==key), None)
# C: dbl-click gap at x=400 (width is 360 now) => collapse
rc,tpC,recC=run([{"t":4.0,"type":"double-click","x":400.0,"y":450.0,"wait_s":2.0}],11,"c",recB)
twC=rect(tpC,"toolwindow-project"); gapC=rect(tpC,"gap-left")
print("C rc=",rc,"tw=",twC,"gap=",gapC)
# D: new process reusing C dir, then dbl-click on the key => back to the remembered width
rc,tpD,recD=run([{"t":4.0,"type":"double-click","key":"gap-left","wait_s":2.0}],11,"d",recC)
twD=rect(tpD,"toolwindow-project")
print("D rc=",rc,"after restore dbl-click tw=",twD)
ok = (twC is None) and gapC and abs(gapC[0]-40)<2 and twD and abs(twD[2]-360)<2
print("VERDICT:", "E3 PASS (collapse persisted, gap remounts at x40, restore width=360)" if ok else "PROBLEM "+str((twC,gapC,twD)))
