import json,io,os,subprocess,datetime
EXE=r"C:\Users\heoo0124\AppData\Local\Temp\v5h10\rel.exe"
GR=r"E:\AIProjects\gitrune"
BASE=r"C:\Users\heoo0124\AppData\Local\Temp\v5h10lead"
env=dict(os.environ); env["GITRUNE_VERSION"]="0.5.0-alpha1"
def snap(tag,extra_env=None,at=16):
    rec=os.path.join(BASE,"rec-"+tag); os.makedirs(rec,exist_ok=True)
    e=dict(env); e["GITRUNE_RECENTS_DIR"]=rec
    if extra_env: e.update(extra_env)
    sp=os.path.join(BASE,tag+".json"); tp=os.path.join(BASE,tag+".tree.json")
    json.dump([{"t":3.0,"type":"tap","key":"stripe-button-git","wait_s":2.2},{"t":5.6,"type":"tap","key":"git-tab-log","wait_s":6.5}],io.open(sp,"w",encoding="utf-8"))
    p=subprocess.Popen([EXE,"--open",GR,"--size","1440x900","--script",sp,"--tree",tp,"--at",str(at),"--fps","240"],stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=e)
    out,err=p.communicate(timeout=200)
    subprocess.call(["taskkill","/F","/PID",str(p.pid)],stderr=subprocess.DEVNULL)
    els=json.load(io.open(tp,encoding="utf-8-sig"))["elements"]
    ts=[x.get("text") for x in els if x.get("text") and str(x.get("text")).startswith(("Today","Yesterday"))]
    return p.returncode,[l for l in (err or b"").decode("utf-8","replace").splitlines() if "script:" in l],ts
now=datetime.datetime.now(datetime.timezone(datetime.timedelta(hours=8)))
print("wall now(+08):",now.strftime("%H:%M"))
rc,bad,ts=snap("tzdef")
print("default rc=",rc,bad,"| buckets:",ts[:8])
hours=[int(str(t).split()[-1].split(":")[0]) for t in ts if str(t).startswith("Today ") and ":" in str(t)]
print("today-hours seen:",sorted(set(hours)),"| local hour:",now.hour)
ok = rc==0 and len(hours)>0 and all(min((h-now.hour)%24,(now.hour-h)%24)<=1 for h in hours)
print("VERDICT:", "HF10 OK real-repo (wall-clock buckets)" if ok else "CHECK")
