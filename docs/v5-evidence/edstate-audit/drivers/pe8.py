import os,json,subprocess,time,shutil
OUT=os.environ['TEMP']+r'\vedit'; SHOP=os.path.join(os.environ['TEMP'],'v5demo','es-demo')
rec=os.path.join(OUT,'rec-p_e8'); shutil.rmtree(rec,ignore_errors=True); os.makedirs(rec)
with open(os.path.join(rec,'settings.toml'),'w') as f:
    f.write("[appearance]\ntheme = \"dark\"\n")
json.dump([{'path':SHOP.replace('\\','/'),'name':'es-demo','openedAtMs':time.time()*1000,'branch':'main'}],open(os.path.join(rec,'recent.json'),'w'))
steps=[{'t':2.0,'type':'double-click','key':'tree-row-2','wait_s':1.5},{'t':4.0,'type':'tap','x':420.0,'y':110.0,'wait_s':1.2}]
json.dump(steps,open(os.path.join(OUT,'p_e8.script.json'),'w'))
env=dict(os.environ); env['GITRUNE_RECENTS_DIR']=rec
with open(os.path.join(OUT,'p_e8.err.txt'),'w') as err:
    p=subprocess.Popen([r'E:\rust-target\debug\gitrune-desktop.exe','--size','1440x900','--at','7.0','--fps','240','--tree',os.path.join(OUT,'p_e8.tree.json'),'--snap',os.path.join(OUT,'p_e8.png'),'--open',SHOP,'--script',os.path.join(OUT,'p_e8.script.json')],stdout=subprocess.DEVNULL,stderr=err,env=env)
    print('pid',p.pid,'rc',p.wait(timeout=90))
print('png',os.path.exists(os.path.join(OUT,'p_e8.png')))
from PIL import Image
im=Image.open(os.path.join(OUT,'p_e8.png')).convert('RGB'); s=im.width/1440.0
for yy in (108,112,116,120,122):
    row=[]
    for xi in range(int(321*s),int(350*s)):
        px='#%02x%02x%02x'%im.load()[xi,int(yy*s)]
        if px not in ('#212326','#1f2024','#26282c'): row.append('%d%s'%(round(321+(xi-321*s)/s),px))
    print(yy, row[:14])
