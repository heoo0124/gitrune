import json,io,os,subprocess
EXE=r"E:\rust-target\debug\gitrune-desktop.exe"
DEMO=r"C:\Users\heoo0124\AppData\Local\Temp\v5demo\shop-h3b"
BASE=r"C:\Users\heoo0124\AppData\Local\Temp\v5h3blead"
rec=os.path.join(BASE,"rec-f2"); os.makedirs(rec,exist_ok=True)
env=dict(os.environ); env["GITRUNE_VERSION"]="0.5.0-alpha1"; env["GITRUNE_RECENTS_DIR"]=rec
tp=os.path.join(BASE,"fold2.tree.json"); sp=os.path.join(BASE,"fold2.script.json")
json.dump([{"t":4.0,"type":"tap","key":"branch-grp-folder-local-feat","wait_s":2.0}],io.open(sp,"w",encoding="utf-8"))
p=subprocess.Popen([EXE,"--open",DEMO,"--size","1440x900","--script",sp,"--tree",tp,"--at","9","--evidence-action","vcs.branches"],stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env)
out,err=p.communicate(timeout=150)
subprocess.call(["taskkill","/F","/PID",str(p.pid)],stderr=subprocess.DEVNULL)
print("rc=",p.returncode)
d=json.load(io.open(tp,encoding="utf-8-sig"))
kids=[e.get("key") for e in d["elements"] if e.get("key") and "branch-row-local-feat" in str(e.get("key"))]
txts=[e["text"] for e in d["elements"] if e.get("text") and "feat/" in str(e.get("text"))]
print("expanded children keys:",kids[:4],"texts:",txts[:4])
