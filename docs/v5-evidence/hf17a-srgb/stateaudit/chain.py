# hf17a state-audit re-capture chain: probe -> vs1..vs4 -> post (captures, fresh dirs under
# %TEMP%\v5h17a\stateaudit\{out,outpost}), then the identity-toggled checkers digest_id /
# pixels_id / postcheck_id. Runs SEQUENTIALLY (one desktop process at a time). Own-PID kill
# inherited. NEVER pid 13004. Exe = canonical debug path (post-fix build).
import os, subprocess, sys, time

D = os.path.join(os.environ["TEMP"], "v5h17a", "stateaudit")
LOG = os.path.join(D, "chain.log")


def sh(name, args=()):
    t0 = time.time()
    with open(LOG, "a", encoding="utf-8") as lg:
        lg.write("== %s start %s\n" % (name, time.strftime("%H:%M:%S")))
        lg.flush()
        rc = subprocess.run([sys.executable, os.path.join(D, name)] + list(args),
                            stdout=lg, stderr=lg, timeout=1500).returncode
        lg.write("== %s rc=%s wall=%.0fs\n" % (name, rc, time.time() - t0))
    print("%s rc=%s" % (name, rc), flush=True)
    return rc


os.makedirs(os.path.join(D, "out"), exist_ok=True)
os.makedirs(os.path.join(D, "outpost"), exist_ok=True)
for n in ("probe.py", "vs1.py", "vs2.py", "vs3.py", "vs4.py"):
    sh(n)
sh("post.py")
sh("digest_id.py")
sh("pixels_id.py")
sh("postcheck_id.py")
print("CHAIN DONE", flush=True)
