import json,io,os,subprocess
EXE=r"E:\rust-target\debug\gitrune-desktop.exe"
DEMO=r"C:\Users\heoo0124\AppData\Local\Temp\v5demo\shop-h7"
BASE=r"C:\Users\heoo0124\AppData\Local\Temp\v5h7lead"
F=os.path.join(DEMO,"eoltarget.txt")
env=dict(os.environ); env["GITRUNE_VERSION"]="0.5.0-alpha1"
io.open(F,"w",newline="\n",encoding="utf-8").write("one\ntwo\nthree\n")
before=open(F,"rb").read()
rec=os.path.join(BASE,"rec-E3"); os.makedirs(rec,exist_ok=True)
e=dict(env); e["GITRUNE_RECENTS_DIR"]=rec
steps=[
 {"t":3.6,"type":"double-click","x":160.0,"y":164.0,"wait_s":2.0},
 {"t":6.0,"type":"tap","key":"status-eol","wait_s":1.5},
 {"t":7.9,"type":"tap","key":"eol-menu-CRLF","wait_s":1.6},
 {"t":9.7,"type":"key","name":"s","cmd":True,"wait_s":2.0},
]
sp=os.path.join(BASE,"E3.json"); tp=os.path.join(BASE,"E3.tree.json")
json.dump(steps, io.open(sp,"w",encoding="utf-8"))
p=subprocess.Popen([EXE,"--open",DEMO,"--size","1440x900","--script",sp,"--tree",tp,"--at","14"],stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=e)
out,err=p.communicate(timeout=150)
subprocess.call(["taskkill","/F","/PID",str(p.pid)],stderr=subprocess.DEVNULL)
t=(err or b"").decode("utf-8","replace")
print("rc=",p.returncode,[l for l in t.splitlines() if "script:" in l])
after=open(F,"rb").read()
els=json.load(io.open(tp,encoding="utf-8-sig"))["elements"]
lab=next((x.get("label") or x.get("text") for x in els if x.get("key")=="status-eol"), None)
dirty=[x.get("text") for x in els if x.get("key","").startswith("editor-tab-dot") ]
print("BEFORE:",repr(before)); print("AFTER:",repr(after)); print("bar label:",lab,"tab dot:",dirty)
ok = before==b"one\ntwo\nthree\n" and after==b"one\r\ntwo\r\nthree\r\n" and lab=="CRLF"
print("VERDICT:", "HF7-B3 INDEPENDENT PASS: mouse LF widget -> CRLF row -> Ctrl+S -> disk CRLF bytes" if ok else "PROBLEM")
