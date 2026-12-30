import re, os
SRC = r"E:\AIProjects\gitrune\apps\desktop\src"
FILES = ['dialogs.rs','commit.rs','conflict.rs','github.rs','settings.rs','stash.rs','worktree.rs','app.rs','logview.rs','menu.rs','notifview.rs']
out = []
for f in FILES:
    lines = open(os.path.join(SRC,f), encoding='utf-8').read().split('\n')
    sites = []
    for i,ln in enumerate(lines):
        for m in re.finditer(r'(?<!Icon)Button::new\(', ln):
            if 'IconButton' in ln[max(0,m.start()-10):m.start()+12]:
                continue
            sites.append((i, m.start()))
    for idx,(i,c0) in enumerate(sites):
        nxt = sites[idx+1][0] if idx+1 < len(sites) else len(lines)
        # forward scan for the first .key( from the site line, stopping at a following Button::new line
        key = None
        buf = []
        j = i
        while j < min(nxt, i+30):
            seg = lines[j] if j>i else lines[j][c0:]
            km = re.search(r'\.key\(([^)]*\)?[^)]*)\)', seg)
            if km:
                key = km.group(1)[:60]
                break
            buf.append(seg.strip()[:100])
            j += 1
        label = re.search(r'Button::new\((.{0,40})', lines[i][c0:]).group(1)
        out.append("%s:%d :: new(%s :: key=%s" % (f, i+1, label.split(')')[0][:36], key))
open(os.path.join(os.environ['TEMP'],'v5h18','sitekeys.txt'),'w',encoding='utf-8').write('\n'.join(out))
print('\n'.join(out))
