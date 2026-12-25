// Generates apps/desktop/src/fileicons.rs: every file-type / node glyph the reference's
// icons.tsx tables map to, vendored verbatim the way the reference renderer prepares them
// (monochrome #6c707e bodies -> currentColor; coloured icons -> their _dark variant body,
// which is what Islands Dark renders).
const fs = require('node:fs');
const path = require('node:path');

const root = 'E:/AIProjects/gitrune/src/ui';
const MONO_LIGHT = '#6c707e';
const MONO_DARK = '#ced0d6';
const COL = /#[0-9a-f]{3,8}\b/gi;

function raw(p) { return fs.existsSync(p) ? fs.readFileSync(p, 'utf8') : null; }
function parse(svg) {
  const open = svg.indexOf('<svg');
  const start = svg.indexOf('>', open) + 1;
  const end = svg.lastIndexOf('</svg>');
  const tag = svg.slice(open, start);
  const w = parseFloat((/\bwidth="([\d.]+)"/.exec(tag) || [])[1] ?? '16');
  const vb = (/\bviewBox="([^"]+)"/.exec(tag) || [])[1] ?? `0 0 ${w} ${w}`;
  const body = svg.slice(start, end)
    .replace(/<!--[\s\S]*?-->/g, '')
    .replace(/<(title|metadata)\b[\s\S]*?<\/\1>/g, '')
    .replace(/>\s+</g, '><')
    .trim();
  return { vb, w, body };
}

// The reference's name -> icon path table (src/ui/icons.tsx ICONS).
const tsx = fs.readFileSync(path.join(root, 'icons.tsx'), 'utf8');
const map = {};
const re = /^\s{2}(?:"([^"]+)"|([A-Za-z0-9_-]+)):\s*"([^"]+)",$/gm;
let m;
while ((m = re.exec(tsx))) { const k = m[1] || m[2]; if (!(k in map)) map[k] = m[3]; }

const wanted = [
  'file', 'file-unknown', 'file-code', 'file-text', 'file-json', 'file-md', 'file-image',
  'file-config', 'file-python', 'file-jupyter', 'file-requirements', 'file-pipenv',
  'file-pyproject', 'file-js', 'file-jsx', 'file-ts', 'file-tsx', 'file-npm', 'file-vue',
  'file-svelte', 'file-jsp', 'file-astro', 'file-yaml', 'file-toml', 'file-html', 'file-xhtml',
  'file-css', 'file-less', 'file-sass', 'file-scss', 'file-xml', 'file-xsd', 'file-shell',
  'file-powershell', 'file-windows', 'file-sql', 'file-graphql', 'file-proto', 'file-csv',
  'file-properties', 'file-ignored', 'file-git', 'file-archive', 'file-binary', 'file-font',
  'file-patch', 'file-java', 'file-kotlin', 'file-kotlin-script', 'file-groovy', 'file-gradle',
  'file-gradle-kts', 'file-maven', 'file-scala', 'file-php', 'file-perl', 'file-c', 'file-cpp',
  'file-h', 'file-objc', 'file-objcpp', 'file-csharp', 'file-fsharp', 'file-swift', 'file-go',
  'file-gomod', 'file-gowork', 'file-rust', 'file-cargo', 'file-cargo-lock', 'file-ruby',
  'file-lua', 'file-zig', 'file-gdscript', 'file-godot', 'file-gdshader', 'file-asciidoc',
  'file-d', 'file-dart', 'file-elixir', 'file-erlang', 'file-haskell', 'file-ocaml',
  'file-clojure', 'file-julia', 'file-r', 'file-nix', 'file-latex', 'file-rst', 'file-docker',
  'file-makefile', 'file-cmake', 'file-bazel', 'file-jenkins', 'file-terraform', 'file-hcl',
  'file-dotenv', 'file-lock', 'file-license', 'file-readme', 'file-log', 'file-http',
  'file-regexp', 'file-manifest', 'file-idl',
  'folder', 'folder-source', 'folder-test', 'folder-resources', 'folder-test-resources',
  'folder-excluded', 'folder-library', 'folder-github', 'module', 'package', 'jvm-test',
];

const statics = [];
const entries = [];
const seenPath = new Map();
for (const name of wanted) {
  const p = map[name];
  if (!p) { console.log('NO MAPPING ' + name); continue; }
  const base = p.startsWith('openidea/') ? path.join(root, p) : path.join(root, 'expui', p);
  let light = raw(base + '.svg');
  let dark = raw(base + '_dark.svg');
  if (!light) { console.log('MISSING ' + name + ' -> ' + p); continue; }
  const L = parse(light);
  const D = dark ? parse(dark) : null;
  const cols = (s) => [...new Set((s.match(COL) || []).map((c) => c.toLowerCase()))];
  const lc = cols(L.body), dc = D ? cols(D.body) : [];
  const mono = lc.length > 0 && lc.every((c) => c === MONO_LIGHT) && (!D || (dc.length > 0 && dc.every((c) => c === MONO_DARK)));
  const src = mono ? L : (D ?? L);
  const body = mono ? L.body.replace(COL, 'currentColor') : src.body;
  const view = src.vb === '0 0 16 16' ? 16.0 : (parseFloat(src.vb.split(' ')[2]) || 16.0);
  const ident = 'gr-' + name.replace(/[^a-z0-9-]/gi, '-');
  let id = name.replace(/-/g, '_').toUpperCase();
  if (id.startsWith('FILE_') === false && id.startsWith('FOLDER') === false && id !== 'MODULE' && id !== 'PACKAGE' && id !== 'JVM_TEST') id = 'FT_' + id;
  if (seenPath.has(p)) id = seenPath.get(p); // same glyph, second name: alias below
  else seenPath.set(p, id);
  const isAlias = statics.some((s) => s.id === id);
  if (!isAlias) {
    statics.push({ id, icon: ident, view, body, path: p });
  }
  entries.push([name, id]);
}

const lines = [];
lines.push('//! V5 W3: the reference\'s file-type / node glyphs (gap G4 icon system), generated');
lines.push('//! from `src/ui/expui/**.svg` + `src/ui/openidea/**.svg` exactly as `src/ui/icons.tsx`');
lines.push('//! prepares them: monochrome bodies (`#6c707e` light / `#ced0d6` dark, icons.tsx:637-638,');
lines.push('//! 684-696) become `currentColor` so the row ink drives them, and the multi-colour glyphs');
lines.push('//! keep their `_dark` variant body verbatim (Islands Dark is the shell\'s default theme).');
lines.push('//! Geometry, viewBox and colours are otherwise untouched; names carry the reference\'s');
lines.push('//! icon id so `icons::ICON_NAMES` maps a file name to its glyph 1:1.');
lines.push('');
lines.push('//! Generated by apps/desktop/scripts/gen-fileicons.mjs — do not hand-edit the bodies.');
lines.push('');
lines.push('use std::collections::HashMap;');
lines.push('');
lines.push('use rune::Icon;');
lines.push('');
for (const s of statics) {
  lines.push(`/// ${s.path}.svg`);
  lines.push(`pub static ${s.id}: Icon = Icon {`);
  lines.push(`    name: "${s.icon}",`);
  lines.push(`    view: ${s.view.toFixed(1)},`);
  lines.push('    body: r##"' + s.body.replace(/r##"/g, 'r#-#"', '') + '"##,');
  lines.push('};');
  lines.push('');
}
lines.push('/// Every glyph by the reference icon name (`file-ts`, `folder-source`, …).');
lines.push('pub fn by_name() -> &' + " 'static HashMap<&'static str, &'static Icon> {");
lines.push('    static MAP: std::sync::OnceLock<HashMap<&\'static str, &\'static Icon>> = std::sync::OnceLock::new();');
lines.push('    MAP.get_or_init(|| {');
lines.push('        let mut m: HashMap<&\'static str, &\'static Icon> = HashMap::new();');
for (const [name, id] of entries) {
  lines.push(`        m.insert("${name}", &${id});`);
}
lines.push('        m');
lines.push('    })');
lines.push('}');
lines.push('');
lines.push('/// How many glyphs are vendored (coverage reporting).');
lines.push('pub const COUNT: usize = ' + statics.length + ';');
lines.push('');
fs.mkdirSync('E:/AIProjects/gitrune/apps/desktop/src', { recursive: true });
fs.writeFileSync('E:/AIProjects/gitrune/apps/desktop/src/fileicons.rs', lines.join('\n') + '\n');
console.log('statics', statics.length, 'entries', entries.length);
