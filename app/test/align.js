// 모든 화면을 언어별로 열고 한국어와 위치나 크기가 다른 항목을 찾습니다: node app/test/align.js [화면 이름 일부] [그림 폴더]
// 정렬 버튼(열 이름 옆의 삼각형), 경로, 오른쪽 맞춤 글자처럼 글자 길이를 따라가는 항목은 제외합니다.
const { chromium } = require('playwright'), http = require('http'), fs = require('fs'), path = require('path');
const APP = path.join(__dirname, '..'), ui = APP + '/ui', want = process.argv[2] || '', shots = process.argv[3], LANGS = ['ko', 'en', 'ja', 'th', 'es', 'id'];
const T = { '.js': 'text/javascript', '.css': 'text/css', '.html': 'text/html', '.json': 'application/json' };
const srv = http.createServer((q, r) => { const f = path.join(ui, q.url === '/' ? 'index.html' : decodeURIComponent(q.url.split('?')[0])); fs.readFile(f, (e, b) => { r.writeHead(e ? 404 : 200, { 'content-type': T[path.extname(f)] || 'text/plain' }); r.end(b) }) });
const pick = (...n) => `(async()=>{ if (S.view!=='files') go('files'); await openDir(home()); await new Promise(r=>setTimeout(r,60)); const l=[...document.querySelectorAll('#flist tr.r')].filter(r=>${JSON.stringify(n)}.some(x=>r.textContent.includes(x))); l.forEach((r,i)=>r.dispatchEvent(new MouseEvent('click',{bubbles:true,ctrlKey:i>0}))) })()`;
const cmd = id => `CMD['${id}'].run()`;
const steps = [
  ['files', '1'], ['file-photo', pick('벚꽃')], ['file-folder', pick('2026 제주')], ['file-many', pick('벚꽃', '성산')], ['file-drive', `S.sel.clear(); openDir('C:\\\\')`], ['drive-d', `openDir('D:\\\\')`],
  ...['overview', 'favs', 'compare', 'multi', 'dupes', 'tags', 'prots', 'usage', 'opened', 'plans', 'logs', 'trash'].map(v => ['v-' + v, `go('${v}')`]),
  ['usagelog', `go('overview'); setTimeout(()=>A.ovtab('1'),80)`], ['overview2', `A.ovtab(''); setTimeout(()=>document.querySelectorAll('.ovc')[1]?.click(),150)`],
  ['dupes-run', `go('dupes'); setTimeout(()=>document.querySelector('#main [data-a=dupfind]').click(),80)`], ['similar', `goDupes(true)`], ['dupes-dir', `goDupes(false); setTimeout(()=>A.dupon?.('1'),50)`],
  ['plans-rule', `D.close(); go('plans'); A.autab('rule')`], ['plans-bundle', `A.autab('bundle')`], ['usage-big', `go('usage'); setTimeout(()=>A.utab?.('big'),80)`], ['usage-cond', `A.utab('cond')`], ['usage-cond-old', `Object.assign(CD, { how: 'old', span: '7' }); load()`], ['usage-cond-x', `Object.assign(CD, { how: 'mod', span: 'x', from: '2030-01-01', to: '2030-01-02' }); load()`],
  ['dual', `go('files'); setTimeout(()=>setDual(true),60)`], ['dual-off', `setDual(false)`], ['tabs', `openTab(S.path)`],
  ...[0, 1, 2, 3, 4, 5, 6].map(i => ['menu' + i, `openTop(${i})`]), ['menu-sort', `openTop(2); setTimeout(()=>over(0,document.querySelectorAll('.menu button')[1]),40)`],
  ['ctx-file', `closeFrom(0); openDir(home()).then(()=>setTimeout(()=>{const r=[...document.querySelectorAll('#flist tr.r')].find(r=>r.textContent.includes('벚꽃')); r.dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,cancelable:true,clientX:500,clientY:200}))},80))`],
  ['ctx-empty', `closeFrom(0); popup(['refresh', { label: t('sort'), icon: 'filter', sub: sortMenu() }, 'newfolder', 'paste', '-', 'all'],500,300)`],
  ['d-settings', `closeFrom(0); ` + cmd('settings')], ['d-settings2', `D.scrollTop=99999`], ['d-reset', `A.rstopen()`], ...['area', 'tag', 'prot', 'fav', 'snap', 'plan', 'log', 'all'].map(k => ['d-reset-' + k, `document.querySelector('dialog.warn')?.close(); rstAsk(document.querySelector('dialog.sub'), '${k}')`]), ['d-about', `document.querySelectorAll('dialog.sub').forEach(x => x.close()); ` + cmd('about')], ['d-net', `dlgNet()`], ['d-ribbon', cmd('ribbon')], ['d-close', `dlgClose()`],
  ['d-newfolder', `D.close(); ` + cmd('newfolder')], ['d-rename1', `D.close(); ${pick('벚꽃')}.then(CMD.rename1.run)`], ['d-move', cmd('move')], ['d-zip', cmd('zip')], ['d-convert', cmd('convert')], ['d-tags', cmd('tag')], ['d-rename', cmd('rename')], ['d-inuse', cmd('inuse')], ['d-purge', cmd('purge')],
  ['d-plan', cmd('schedule')], ['d-rule', cmd('rules')], ['d-bundle', cmd('newbundle')], ['d-clean', cmd('emptydirs')], ['d-clean2', cmd('broken')], ['d-clean3', cmd('installers')], ['d-relink', cmd('relink')], ['d-backup', cmd('backup')], ['d-restore', cmd('restore')], ['d-prot', `dlgProt()`], ['d-dup', `dlgDup()`], ['d-paths', `dlgPaths(null)`],
  ['d-pdfmerge', `D.close(); ` + cmd('pdfmerge')], ['d-pdfsplit', `D.close(); ` + cmd('pdfsplit')],
  ['scan', `D.close(); ` + cmd('firstscan')], ['ask', `A.scanhide()`],
  ['bar-new', `go('files'); Object.assign(NW, { v: '0.2.0', can: true, show: true }); drawNews()`], ['bar-down', `NW.step = { phase: 'down', done: 2e6, all: 5e6 }; drawNews()`], ['bar-wait', `NW.step = { phase: 'wait' }; drawNews()`], ['bar-fail', `NW.step = { phase: 'fail', why: 'net' }; drawNews()`],
  ['bar-health', `NW.show = false; NW.step = { phase: '' }; drawNews(); hSet(Object.fromEntries(S.drives.map((d, i) => [d.id, { level: 'bad', why: ['spare'], tell: !i }])))`],
  ['jobs', `A.hphide(); (() => { const j = (id, state, o) => ({ id, state, at: 3, total: 9, bytes: 0, all: 0, now: '벚꽃.jpg', kind: 'copy', n: 9, name: '벚꽃.jpg', to: 'D:\\\\사진 백업', done: 3, skipped: 0, bad: 0, fails: [], can: true, ...o }); jopen = true; S.jobs = [j(1, 'run'), j(2, 'pause'), j(3, 'part', { bad: 1, at: 9, fails: [{ path: 'C:\\\\a.txt', why: 'busy', to: null }] })]; drawJobs(); drawStatus() })()`],
];
/* 내용이 있는 화면: 즐겨찾기, 태그, 보호 목록, 예약, 규칙, 작업 묶음, 스냅샷을 채운 뒤 다시 엽니다 */
const U = 'C:\\Users\\me\\', J = U + 'Pictures\\2026 제주 여행', B = 'D:\\사진 백업', when = (rep, o) => ({ rep, date: '2027-01-02', wd: [1], md: '1', time: '22:00', skip: false, ...o }), last = { at: '2026-12-27 22:00', n: 12, bad: 0, why: '' }, plan = { on: true, sub: true, kind: '', days: 0, both: false, fmt: '', bundle: 0, to: '' }, rule = { on: true, from: U + 'Pictures', sub: false, all: true, now: true, to: '', into: '', tag: '', names: {} };
const seed = {
  set: { scanned: true, multi: [J, B], cmp: { l: J, r: B, mode: 'backup' } }, prot: [U + 'Documents', J + '\\IMG_4035.JPG'], marks: { favs: [J, J + '\\IMG_4035.JPG', U + 'Pictures\\벚꽃.jpg'], groups: [{ name: '여행', hot: true, shut: false, items: [J] }, { name: '비어 있음', shut: false, items: [] }], names: ['가족', '여행'], tags: [[J, ['가족', '여행']], [U + 'Pictures\\벚꽃.jpg', ['가족']]] },
  auto: {
    plans: [{ ...plan, id: 1, name: '오래된 파일 정리', act: 'trash', from: U + 'Pictures', days: 30, when: when('month'), last }, { ...plan, id: 2, name: '제주 백업', act: 'sync', from: J, to: B, when: when('week', { wd: [1, 3] }), last }, { ...plan, id: 3, on: false, name: 'MP3 변환', act: 'convert', from: U + 'Pictures', kind: 'music', fmt: 'mp3', when: when('once', { skip: true }), last: null }],
    rules: [{ ...rule, id: 11, name: '사진 모으기', cond: [{ k: 'kind', v: 'image' }, { k: 'age', v: '60' }], act: 'copy', to: B, into: 'ym', last }, { ...rule, id: 12, on: false, name: '문서 치우기', now: false, cond: [{ k: 'ext', v: 'pdf, docx' }], act: 'trash', last: null }],
    bundles: [{ id: 21, name: '줄여서 백업', steps: [{ k: 'resize', v: '1920' }, { k: 'convert', v: 'jpg' }, { k: 'copy', v: B }] }], snaps: [{ id: 31, name: '기획안', at: '2026-12-26 18:20', items: [{ path: J, dir: true, app: 'explorer' }, { path: 'D:\\없음.docx', dir: false, app: 'Word' }] }],
  },
};
const act = (k, to, ...n) => `(async () => { const at = ${JSON.stringify(U + 'Pictures')}; await job({ kind: '${k}', items: ${JSON.stringify(n)}.map(x => it1(at + '\\\\' + x)), to: ${JSON.stringify(to)}, name: '', clash: 'both' }) })()`;
const full = [
  ['full-favs', `go('favs')`], ['full-fav-grp', `A.favtab('grp')`], ['full-fav-new', `A.fgnew()`], ['full-fav-edit', `D.close(); A.fgren('여행')`], ['full-fav-all', `D.close(); A.favtab('')`], ['full-fav-file', `A.favtab('file')`], ['full-fav-dirs', `A.favtab('dir')`], ...['tags', 'prots', 'multi', 'opened', 'compare', 'plans'].map(v => ['full-' + v, `go('${v}')`]), ['full-rule', `A.autab('rule')`], ['full-bundle', `A.autab('bundle')`], ['full-editplan', `A.autab('plan'); dlgPlan(AU.plans[1])`], ['full-both', `D.close(); go('compare'); setTimeout(() => A.cmmode('both'), 60)`],
  ['full-copy', act('copy', B, '벚꽃.jpg')], ['full-trash', act('trash', null, '증명사진.jpg') + `.then(() => go('trash'))`], ['full-logs', `go('logs')`], ['full-log', `document.querySelector('[data-log]') && dlgLog(+document.querySelector('[data-log]').dataset.log)`],
  ['full-clash', `D.close(); send('copy', [${JSON.stringify(J + '\\메모.txt')}], ${JSON.stringify(B)}); 0`],
];
const snap = () => { // 보이는 요소의 위치와 크기
  const out = [], app = document.querySelector('#app'), top = document.querySelector('#menubar [aria-expanded=true]')?.getBoundingClientRect().left || 0; // 메뉴 모음은 단어 사이 간격만 같으므로, 펼친 메뉴는 그 단어를 기준으로 비교합니다
  for (const e of app.querySelectorAll('*')) {
    if (e.closest('svg') && e.tagName !== 'svg' || e.closest('.w > i') || e.closest('#menubar, tr.fg .num') || ['OPTION', 'BR', 'COL', 'COLGROUP'].includes(e.tagName)) continue;
    const r = e.getBoundingClientRect(); if (!r.width && !r.height) continue; const cs = getComputedStyle(e); if (cs.visibility === 'hidden') continue;
    const inl = cs.display === 'inline'; if (inl) continue;
    const box = cs.borderTopWidth !== '0px' || cs.backgroundColor !== 'rgba(0, 0, 0, 0)' || ['BUTTON', 'INPUT', 'SELECT', 'DIALOG'].includes(e.tagName);
    let s = '', p = e; for (let i = 0; p && p !== app && i < 4; i++, p = p.parentElement) s = (p.id ? '#' + p.id : p.tagName.toLowerCase() + (typeof p.className === 'string' && p.className ? '.' + p.className.trim().split(/\s+/).join('.') : p.tagName === 'svg' ? '' : '')) + (p.dataset?.a && i < 2 ? `[${p.dataset.a}${p.dataset.v ? '=' + p.dataset.v.slice(0, 14) : ''}]` : '') + (s ? '>' + s : '');
    out.push([s, +(r.left - (e.parentElement.closest('#pop') ? top : 0)).toFixed(1), +r.top.toFixed(1), +r.width.toFixed(1), +r.height.toFixed(1), box ? 1 : 0, (e.children.length ? '' : e.textContent).slice(0, 24)]);
  }
  return out;
};
(async () => {
  await new Promise(r => srv.listen(0, r)); const url = `http://127.0.0.1:${srv.address().port}/`, b = await chromium.launch(process.env.CHROME ? { executablePath: process.env.CHROME } : {}), all = {};
  const ready = p => p.waitForFunction(() => window.__log?.some(x => x[0] === 'load_index')).then(() => p.waitForTimeout(150));
  LANGS.forEach(l => all[l] = {});
  await Promise.all(LANGS.flatMap(l => [steps, full].map(async list => {
    if (want && !list.some(([n]) => new RegExp(want).test(n))) return;
    const c = await b.newContext({ viewport: { width: +process.env.VW || 1360, height: +process.env.VH || 880 }, colorScheme: 'light' }), p = await c.newPage(); p.on('pageerror', e => console.log(l, '오류', e.message));
    await p.route('http://thumb.localhost/**', r => r.fulfill({ contentType: 'image/svg+xml', body: '<svg xmlns="http://www.w3.org/2000/svg" width="8" height="6"/>' }));
    const first = { index: { files: 83471, made: '2026-12-28 22:40' }, set: { scanned: true }, ...(list === full ? seed : {}) }; first.set = { ...first.set, lang: l };
    await p.addInitScript(x => { for (const k in x) localStorage.setItem('fake-' + k, JSON.stringify(x[k])) }, first); await p.addInitScript({ path: APP + '/test/fake.js' }); await p.goto(url); await ready(p);
    const gap = await p.evaluate(() => { const l = [...document.querySelectorAll('#menubar button')].map(b => { const r = document.createRange(); r.selectNodeContents(b); return r.getBoundingClientRect() }); return l.slice(1).map((r, i) => Math.round(r.left - l[i].right)) }); if (list === steps && gap.some(x => x !== 26)) { console.log(l, '메뉴 간격', gap.join()); process.exitCode = 1 }
    for (const [n, js] of list) {
      try { await p.evaluate(js + ';0') } catch (e) { console.log(l, n, e.message.split('\n')[0]) } await p.waitForTimeout(+process.env.MS || 260);
      if (want && !new RegExp(want).test(n)) continue; await p.evaluate(() => { try { hideToast() } catch { } document.querySelector('#tip').hidden = true }); all[l][n] = await p.evaluate(snap); if (shots) await p.screenshot({ path: `${shots}/${n}.${l}.png` });
    }
  })));
  let total = 0;
  for (const [n] of [...steps, ...full]) {
    const k = all.ko[n]; if (!k) continue; const bad = new Map(), skip = /button\.jc>span>span\.w>span$|button\.todo[.\w]*>span\.w>span$|(num|sar|chip|lf|rec|small\.mute)>span\.w>span$|lnk[.\w]*\[(dupgo|dir)=|span.mute.cut$|span\.w\.wi>span>svg$|th[.\w]*>button\[t?sort[^\]]*\](>svg|>span.*)?$|div\.crumb>|>dl[.\w]*>dd|>span\.grow$|span\.mute\.num$/; let note = '';
    for (const l of LANGS.slice(1)) { if (!all[l][n]) continue;
      const o = all[l][n]; if (o.length !== k.length) note += ` ${l}:요소 ${o.length}/${k.length}`; let j = 0;
      for (let i = 0; i < k.length; i++) { let q = j; while (q < o.length && o[q][0] !== k[i][0]) q++; if (q >= o.length) continue; j = q + 1; const a = k[i], c = o[q], d = [c[1] - a[1], c[2] - a[2], a[5] ? c[3] - a[3] : 0, a[5] ? c[4] - a[4] : 0]; if (d.some(v => Math.abs(v) > (+process.env.TOL || .6)) && !skip.test(a[0])) { const m = bad.get(i) || [a, {}]; m[1][l] = d.map(v => Math.round(v)).join(','); bad.set(i, m) } }
    }
    total += bad.size; if (bad.size || note) console.log(`\n## ${n}: ${bad.size}개${note}`); [...bad.values()].slice(0, +process.env.N || 6).forEach(([a, m]) => console.log('  ', a[0].slice(-90), JSON.stringify(a[6]), Object.entries(m).map(([l, d]) => `${l}(${d})`).join(' ')));
  }
  console.log(total ? `\n위치가 다른 항목 ${total}개` : '\n모두 같음'); await b.close(); srv.close(); process.exitCode ||= total ? 1 : 0;
})();
