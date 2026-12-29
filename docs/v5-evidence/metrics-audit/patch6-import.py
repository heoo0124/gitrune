# -*- coding: utf-8 -*-
src = open("app.rs", encoding="utf-8").read()
src = src.replace('''mod tests_metrics_audit {
    use super::*;
''', '''mod tests_metrics_audit {
    use super::*;
    use super::tests::w3_repo;
''')
open("app.rs", "w", encoding="utf-8", newline="\n").write(src)
print("ok")
