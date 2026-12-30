import re, os, json
SRC = r"E:\AIProjects\gitrune\apps\desktop\src"

CONVERT = set("""update-reset-remote update-ok update-cancel pull-ok pull-cancel merge-ok merge-cancel rebase-ok rebase-cancel
remotes-ok re-ok re-cancel remote-remove-ok remote-remove-cancel reset-up-ok reset-up-cancel delremote-ok delremote-cancel
delheld-ok delheld-cancel pushrej-merge pushrej-rebase pushrej-cancel reset-ok reset-cancel checkout-rev-ok checkout-rev-cancel
np-create np-cancel
commit-button commit-push-button commit-options-close rollback-run rollback-cancel cl-cancel cl-ok move-cancel move-ok
delete-list-cancel delete-list-delete delete-files-cancel delete-files-delete
cf-conclude cf-accept-yours cf-accept-theirs cf-merge cf-close merge-retry merge-open-file merge-close-tab
merge-accept-yours merge-accept-theirs merge-cancel merge-apply merge-confirm-ok merge-confirm-cancel
pr-details-open-browser pr-details-checkout pr-details-create checkout-ok checkout-cancel pr-create-submit
pr-create-draft-submit remote-branch-ok remote-branch-cancel
settings-ok settings-cancel settings-apply
stash-create stash-cancel unstash-ok unstash-cancel drop-stash-ok drop-stash-cancel
wtd-close nw-create nw-cancel format!("{key}-ok") format!("{key}-cancel")
welcome-open welcome-clone remove-dialog-cancel remove-dialog-remove group-dialog-cancel group-dialog-ok
welcome-clone-cancel welcome-clone-go unsaved-dialog-cancel unsaved-dialog-discard unsaved-dialog-save
new-branch-cancel new-branch-create merge-branch-cancel about-ok
log-paths-cancel log-paths-ok log-tag-cancel log-tag-create log-rename-cancel log-rename-ok
delete-dialog-cancel delete-dialog-delete rename-dialog-cancel rename-dialog-ok put-label-cancel localHistory.label
local-history-close read-only-ok read-only-cancel""".split())

KEEP = set("""pr-retry pr-install-gh pr-run-auth-login pr-selector-view pr-error-retry pr-details-retry pr-create-retry
set-proxy-check set-keymap-restore set-issue-jira set-issue-youtrack set-issue-github set-git-test
find-replace-one find-replace-all log-load-newer log-msg-hash log-parent log-branch-popup-select""".split())

FILES = ['dialogs.rs','commit.rs','conflict.rs','github.rs','settings.rs','stash.rs','worktree.rs','app.rs','logview.rs','menu.rs','notifview.rs']
report, overflow_flags, misses = [], [], []
conv_done = set()

for f in FILES:
    path = os.path.join(SRC, f)
    lines = open(path, encoding='utf-8').read().split('\n')
    sites = []
    for i, ln in enumerate(lines):
        for m in re.finditer(r'(?<!Icon)Button::new\(', ln):
            sites.append((i, m.start()))
    edits = 0
    for idx, (i, c0) in enumerate(sites):
        nxt = sites[idx + 1][0] if idx + 1 < len(sites) else len(lines)
        key = None
        j = i
        while j < min(nxt, i + 30):
            seg = lines[j] if j > i else lines[j][c0:]
            km = re.search(r'\.key\((.+?)\)(?:\s*[,;\)\.]|$)', seg)
            if km:
                key = km.group(1).strip().rstrip(',')
                break
            j += 1
        kname = key.strip('"') if key and key.startswith('"') else (key or '')
        # overflow-host audit: any fixed .h(2x)/.h(3x) within the host chain window
        host = '\n'.join(lines[max(0, i - 14):i + 1])
        hm = re.findall(r'\.h\((2[0-9](?:\.0)?)\)', host)
        if hm:
            overflow_flags.append("%s:%d key=%s hosts .h(%s)" % (f, i + 1, kname, ','.join(hm)))
        if kname in CONVERT or key in CONVERT:
            conv_done.add(kname)
            # rewrite in place
            ln = lines[i]
            assert ln[c0:c0 + len('Button::new(')] == 'Button::new('
            lines[i] = ln[:c0] + 'theme::dialog_button(' + ln[c0 + len('Button::new('):]
            edits += 1
            report.append("CONV %s:%d %s" % (f, i + 1, kname))
        elif any(kname.startswith(k) for k in KEEP) or (kname and any(k in kname for k in ('log-parent',))):
            report.append("KEEP %s:%d %s" % (f, i + 1, kname))
        else:
            misses.append("UNCLASSIFIED %s:%d key=%s" % (f, i + 1, key))
    if edits:
        open(path, 'w', newline='\n', encoding='utf-8').write('\n'.join(lines))
        report.append("-- %s: %d edits flushed" % (f, edits))

missing = sorted(CONVERT - conv_done)
print('\n'.join(report[-14:]))
print("TOTAL CONV=%d expected=109 missing=%d" % (len(conv_done), len(missing)))
if missing: print("MISSING:", missing)
if misses: print("MISSES:", misses)
print("OVERFLOW-HOST FLAGS (fixed .h near site, incl keeps):")
print('\n'.join(overflow_flags))
