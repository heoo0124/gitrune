import json,io,os,subprocess
EXE=r"E:\rust-target\release\gitrune-desktop.exe"
DEMO=r"C:\Users\heoo0124\AppData\Local\Temp\v5h5lead\shop-h5l"
BASE=r"C:\Users\heoo0124\AppData\Local\Temp\v5h5rel"
env=dict(os.environ); env["GITRUNE_VERSION"]="0.5.0-alpha1"
rec=os.path.join(BASE,"rec2"); os.makedirs(rec,exist_ok=True)
e=dict(env); e["GITRUNE_RECENTS_DIR"]=rec
sp=os.path.join(rec,"r.json"); tp=os.path.join(rec,"r.tree.json")
json.dump([{"t":2.6,"type":"tap","key":"stripe-button-git","wait_s":1.4},
 {"t":4.2,"type":"tap","key":"tw-git-options","wait_s":0.9},
 {"t":5.3,"type":"tap","key":"tw-git-opt-resize","wait_s":0.9},
 {"t":6.4,"type":"tap","key":"tw-git-opt-resize-up","wait_s":2.0}],io.open(sp,"w",encoding="utf-8"))
p=subprocess.Popen([EXE,"--open",DEMO,"--size","1440x900","--script",sp,"--tree",tp,"--at","10"],stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=e)
out,err=p.communicate(timeout=150); subprocess.call(["taskkill","/F","/PID",str(p.pid)],stderr=subprocess.DEVNULL)
d=json.load(io.open(tp,encoding="utf-8-sig"))
h=next((x["rect"] for x in d["elements"] if x.get("key")=="toolwindow-git"), None)
print("rc=",p.returncode,"git h after row tap=", h and h[3])
print("VERDICT:", "RELEASE HAS HF5 (+40 -> 320)" if (h and abs(h[3]-320)<2) else "PROBLEM")
