// 실행 파일에 실제로 들어가는 오픈 소스와 그 라이선스 글을 모아 ui/licenses.json을 만듭니다. 부품이나 버전을 바꾸면 다시 돌립니다: node app/licenses.js
// --check를 붙이면 지금 파일이 맞는지만 봅니다.
const { execSync } = require('child_process'), fs = require('fs'), path = require('path');
const own = n => fs.readFileSync(path.join(__dirname, 'licenses', n), 'utf8'), out = path.join(__dirname, 'ui/licenses.json');
const m = JSON.parse(execSync('cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc', { cwd: path.join(__dirname, '..'), maxBuffer: 1 << 28 }));
const P = new Map(m.packages.map(p => [p.id, p])), N = new Map(m.resolve.nodes.map(n => [n.id, n])), seen = new Set();
// 만들 때만 쓰는 것과 시험용은 빼고, 실행 파일에 이어지는 것만 따라갑니다.
(function go(id) { if (seen.has(id) || P.get(id).targets.some(t => t.kind.includes('proc-macro'))) return; seen.add(id); for (const d of N.get(id).deps) if (d.dep_kinds.some(k => k.kind === null)) go(d.pkg) })(m.packages.find(p => p.name === 'filebrook').id);
const tidy = s => s.replace(/\r/g, '').replace(/[ \t]+$/gm, '').replace(/\n{3,}/g, '\n\n').trim(), texts = [], keep = s => { s = tidy(s); let i = texts.indexOf(s); return i < 0 ? texts.push(s) - 1 : i }, list = [];
const add = (name, version, license, home, files) => list.push([name, version, license, home || '', files.map(keep)]);
const who = p => (p.authors.map(a => a.replace(/ <.*/, '')).join(', ') || p.name + ' contributors'), mit = by => own('mit.txt').replace(/^MIT License\s*/, 'MIT License\n\n').replace(/Copyright \(c\) .*/, 'Copyright (c) ' + by);
const files = (p, all) => { const d = path.dirname(p.manifest_path), f = fs.readdirSync(d, { withFileTypes: true }).filter(x => x.isFile() && /^(licen[sc]e|copying|notice|copyright|unlicense)/i.test(x.name)).map(x => x.name).sort(); if (all) return f.map(x => fs.readFileSync(path.join(d, x), 'utf8')); const pick = f.filter(x => /mit/i.test(x)); return (/\bOR\b|\//.test(p.license || '') && /\bMIT\b/.test(p.license) && !/ AND /.test(p.license) && pick.length ? pick : f).map(x => fs.readFileSync(path.join(d, x), 'utf8')) };
const all = [...seen].map(id => P.get(id)).filter(p => p.source), like = n => files(all.find(p => p.name === n), true);
// 라이선스 글을 함께 넣지 않은 것은 같은 글을 만든 사람의 이름과 함께 넣습니다.
const none = { 'alloc-stdlib': () => like('alloc-no-stdlib'), selectors: () => like('cssparser') };
for (const p of all) { let f = files(p); if (!f.length) { if (none[p.name]) f = none[p.name](); else if (p.license === 'MIT') f = [mit(who(p))]; else throw Error('라이선스 글이 없음: ' + p.name + ' ' + p.license) } add(p.name, p.version, p.license, p.repository || p.homepage, f) }
const webp = path.dirname(all.find(p => p.name === 'libwebp-sys').manifest_path) + '/vendor/';
add('Rust standard library', '', 'MIT OR Apache-2.0', 'https://github.com/rust-lang/rust', [mit('The Rust Project Contributors')]); add('libwebp', '', 'BSD-3-Clause', 'https://chromium.googlesource.com/webm/libwebp', ['COPYING', 'PATENTS'].map(x => fs.readFileSync(webp + x, 'utf8')));
add('Lucide', '', 'ISC AND MIT', 'https://lucide.dev', [own('lucide.txt')]); add('Microsoft WebView2 Loader', '', 'BSD-3-Clause', 'https://www.nuget.org/packages/Microsoft.Web.WebView2', [own('webview2.txt')]); add('NSIS', '', 'Zlib AND bzip2-1.0.6 AND CPL-1.0', 'https://nsis.sourceforge.io', [own('nsis.txt')]);
add('GeoNames, Natural Earth, southkorea-maps', '', 'CC-BY-4.0 AND public domain', 'https://www.geonames.org', [own('places.txt')]);
list.sort((a, b) => a[0].toLowerCase() < b[0].toLowerCase() ? -1 : 1);
// Filebrook의 사용권 계약. 설치 화면(installer.nsh)과 정보 창이 같은 글을 씁니다. 번역문 아래에는 영어 원문이 그대로 있어야 합니다.
const plain = s => tidy(s).replace(/^---$/gm, '').replace(/^#+ /gm, '').replace(/^> /gm, '').replace(/\[([^\]]+)\]\(#[^)]*\)/g, '$1').replace(/<(https?:[^>]+)>/g, '$1').replace(/\*{2,3}|`/g, '').replace(/\n{3,}/g, '\n\n');
const mine1 = plain(fs.readFileSync(path.join(__dirname, '../LICENSE'), 'utf8')), mine = Object.fromEntries(['ko', 'en', 'ja', 'th', 'es', 'id'].map(l => [l, tidy(own(`filebrook/${l}.txt`).replace(/^\uFEFF/, ''))]));
if (process.argv.includes('--plain')) { console.log(mine1); process.exit() }
for (const l in mine) if (!mine[l].endsWith(mine1)) throw Error(`filebrook/${l}.txt에 LICENSE와 같은 영어 원문이 없음`);
const s = JSON.stringify({ mine, list, texts }) + '\n';
if (process.argv.includes('--check')) { if (fs.readFileSync(out, 'utf8').replace(/\r/g, '') !== s) { console.log('ui/licenses.json이 지금 부품과 다릅니다. node app/licenses.js를 돌려 주세요.'); process.exit(1) } console.log(`라이선스 ${list.length}개 확인`) } else { fs.writeFileSync(out, s); console.log(`${list.length}개, 글 ${texts.length}가지, ${Math.round(s.length / 1024)}KB`) }
