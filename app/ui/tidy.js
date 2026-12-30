'use strict';
/* 중복 파일과 비슷한 사진. 찾은 묶음을 보여 주고, 지울 것은 사람이 고릅니다 */
const DU = { photo: false, tab: [0, 1].map(() => ({ groups: null, n: 0, made: '', state: { run: false }, at: null, del: new Set(), info: new Map(), y: 0 })) }, dt = () => DU.tab[+DU.photo];
TS.dup0 = ['gain', false]; TS.dup1 = ['gain', false];
function goDupes(photo) { DU.photo = photo; S.view === 'dupes' ? VIEWF.dupes() : go('dupes') }
async function onDupes(v) { const x = DU.tab[+v.photo], was = x.state.run; x.state = v.state; if (S.view !== 'dupes' || v.photo !== DU.photo) { if (was && v.state.ok) toast(t(v.photo ? 'dup.donep' : 'dup.done'), t('jobs.see'), () => goDupes(v.photo)); return } if (v.state.run && was && $('#dupn')) return dupTick(); VIEWF.dupes(!v.state.run) }
/* 찾을 범위: 전체 저장 공간, 또는 고른 폴더와 그 하위 폴더 */
const dupDirs = () => cfg('dup').on ? cfg('dup').dirs.filter(driveOf) : [], dupWas = () => (dt().dirs || []).map(low).sort().join('|') !== dupDirs().map(low).sort().join('|');
function dupBar() {
  const { on, dirs } = cfg('dup'), x = dt(), off = x.state.run ? 'disabled' : '';
  return `<div class="bar dupw"><span class="mute">${T('dup.scope')}</span><div class="seg">${[['', 'dup.all', !on], ['1', 'dup.only', on]].map(([v, k, p]) => `<button data-a="dupon" data-v="${v}" aria-pressed="${p}" ${off}>${T(k)}</button>`).join('')}</div>${on ? dirs.map(p => `<span class="tagc" data-on="1"><button data-a="dupout" data-v="${esc(p)}" title="${esc(t('dup.out', { n: where(p) }))}" ${off}>${esc(nameOf(p))}${ic('x')}</button></span>`).join('') + `<button class="btn sm" data-a="dupdirs" ${off}>${T('dup.pickd', 0, 'folder')}</button>` : ''}<span class="grow"></span>${x.made && !off && dupWas() ? `<span class="mute">${T('dup.moved')}</span><button class="btn sm primary" data-a="dupfind">${T('dup.again')}</button>` : ''}</div>`;
}
let DP = null;
function dlgDup() {
  DP = { at: new Map(cfg('dup').dirs.map(p => [low(p), p])), open: new Map(S.drives.map(d => [low(d.path), d.path])), deep: true };
  ask(t('dup.pickt'), `<p class="mute" style="margin-top:0">${T('dup.pickp')}</p><div class="pickl" id="dpick" style="height:380px;padding:6px"></div><p class="help" id="dpn" style="min-height:20px"></p>`, T('ok'), () => { setCfg('dup', { on: DP.at.size > 0, dirs: [...DP.at.values()] }); VIEWF.dupes(false) }); drawDp(); Promise.all(S.drives.map(d => S.kids[low(d.path)] || readKids(d.path))).then(drawDp);
}
function drawDp() { if (!$('#dpick')) return; chkTree($('#dpick'), DP, 'dptw', 'dpck'); const gd = [...DP.at.values()].some(p => /google drive/i.test(driveOf(p)?.label)); $('#dpn').textContent = t('multi.n', { n: num(DP.at.size) }) + (gd ? ' ' + t('dup.gd') : '') }
const dupPct = s => s.all ? Math.min(100, s.done / s.all * 100) : 0;
const dupText = s => !s.all ? t('dup.look') : DU.photo ? t('dup.photos', { a: num(s.done), b: num(s.all) }) : t('dup.read', { p: Math.floor(dupPct(s)) });
function dupTick() { const s = dt().state; $('#dupn').textContent = dupText(s); $('#dupb').style.width = dupPct(s) + '%' }
const dupGroup = p => dt().groups.find(g => g.files.some(f => f.path === p));
const dupDel = () => dt().groups ? dt().groups.flatMap(g => g.files.filter(f => dt().del.has(f.path))) : [];
VIEWF.dupes = async (read = true) => {
  const ph = DU.photo, x = dt();
  if (read || !x.groups) { const r = await invoke('dup_list', { photo: ph }); if (r.state.run || !x.state.run) x.state = r.state; Object.assign(x, { groups: r.groups, n: r.n, made: r.made, dirs: r.dirs }); const all = new Set(r.groups.flatMap(g => g.files.map(f => f.path))); x.del = new Set([...x.del].filter(p => all.has(p))); x.info.clear(); for (const g of r.groups) dupLeave(g); if (S.view !== 'dupes' || ph !== DU.photo) return }
  const G = x.groups, g = G.find(y => y.id === x.at) || [...G].sort((a, b) => b.gain - a.gain)[0], del = dupDel(), id = 'dup' + +ph, ly = $('#dupl')?.scrollTop || 0, same0 = g && $('#dupc')?.dataset.g === id + g.id, cy = same0 ? $('#dupc').scrollTop : 0, foc = document.activeElement?.closest?.('#dupl') != null; if (g) x.at = g.id;
  const empty = x.state.run ? `<div class="empty grow"><b id="dupn" class="num">${dupText(x.state)}</b><div class="pb${x.state.all ? '' : ' any'}" style="width:320px;margin:14px auto"><i id="dupb" style="width:${dupPct(x.state)}%"></i></div><p>${T('dup.bg')}</p><button class="btn" data-a="dupstop">${T('sc.stop')}</button></div>`
    : !x.made ? S.index || cfg('dup').on ? `<div class="empty grow"><b>${T(ph ? 'dup.startp' : 'dup.start')}</b><p>${T(ph ? 'dup.howp' : 'dup.how')}</p>${cfg('dup').on && !dupDirs().length ? `<button class="btn primary" data-a="dupdirs">${T('dup.pickd', 0, 'folder')}</button>` : `<button class="btn primary" data-a="dupfind">${T('dup.go', 0, 'scan')}</button>`}</div>` : `<div class="empty grow"><b>${T('dup.need')}</b><br><button class="btn primary" data-a="cmd" data-v="firstscan">${T('search.go')}</button></div>`
    : !g ? `<div class="empty grow"><b>${T(ph ? 'dup.nonep' : 'dup.none')}</b>${T('dup.noneh')}</div>` : '';
  const cols = [{ k: 'name', min: 160, t: t('col.name'), v: g => base(g.files[g.keep].path), f: g => { const f = g.files[g.keep], pic = thumb({ kind: g.kind, path: f.path }, 64); return `<span class="fn">${pic ? `<span class="th">${pic}</span>` : ic(FIC[g.kind] || 'file')}<b class="cut" title="${esc(base(f.path))}">${esc(base(f.path))}</b></span>` } }, { k: 'n', t: t('dup.n'), w: 78, n: 1, v: g => g.files.length, f: g => { const k = g.files.filter(f => x.del.has(f.path)).length; return num(g.files.length) + (k ? `<span class="mute">, -${num(k)}</span>` : '') } }, { k: 'gain', t: t('dup.gain'), w: 124, n: 1, f: g => size(g.gain) }];
  $('#main').innerHTML = vhead('dupes') + vtabs('duptab', ['dup.same', 'c.similar.s'].map((k, i) => [i || '', k, +ph === i, DU.tab[i].made ? ' ' + num(DU.tab[i].n) : ''])) + dupBar() + (empty || `<div class="two"><div><div class="list" id="dupl">${table(id, cols, G, y => `data-g="${y.id}" aria-selected="${y === g}" tabindex="0"`)}</div></div><div><div class="cmp" id="dupc" data-g="${id}${g.id}"></div></div></div>`) + (g && !empty ? `<div class="foot"><span>${del.length ? t('dup.sel', { n: num(del.length), s: size(del.reduce((a, f) => a + f.size, 0)) }) : `<span class="mute">${x.n > G.length ? t('dup.top', { n: num(G.length), k: num(x.n) }) : t('dup.hint')}</span>`}</span><span class="grow"></span><button class="btn" data-a="duppick">${T('dup.pick')}</button><button class="btn primary" data-a="duptrash" ${del.length ? '' : 'disabled'}>${T('dup.bin', 0, 'trash')}</button></div>` : '');
  if (empty) return; $('#dupl').scrollTop = ly; dupCards(g); $('#dupc').scrollTop = cy; if (foc) $(`#dupl [data-g="${g.id}"]`)?.focus({ preventScroll: true });
  if (!x.info.has(g.id)) { const r = await invoke('dup_info', { paths: g.files.slice(0, 100).map(f => f.path) }); x.info.set(g.id, r); if ($('#dupc')?.dataset.g === id + g.id) { const y = $('#dupc').scrollTop; dupCards(g); $('#dupc').scrollTop = y } }
};
function dupCards(g) {
  const x = dt(), I = x.info.get(g.id) || [], k0 = g.keep, vis = ['image', 'video'].includes(g.kind), f0 = g.files[k0], i0 = I[k0] || {}, dd = (l, v, w) => `<dt>${l}</dt><dd class="num${v !== w ? ' diff' : ''}">${v || t('nodate')}</dd>`;
  $('#dupc').innerHTML = `<h2>${esc(base(f0.path))}</h2><p>${T('dup.why', { w: t('dup.w.' + g.why) })}</p><div class="cards">${g.files.slice(0, 100).map((f, i) => { const on = x.del.has(f.path), d = I[i] || {}, pic = thumb({ kind: g.kind, path: f.path }, 256), at = parent(f.path); return `<article class="dc${on ? ' del' : ''}" data-dc="${esc(f.path)}"><div class="stage">${pic || ic(FIC[g.kind] || 'file')}${i === k0 ? `<span class="rec">${T('dup.rec')}</span>` : ''}</div><h3>${esc(base(f.path))}${byProt(f.path) ? shd() : ''}</h3><button class="lnk p" data-a="dupgo" data-v="${esc(f.path)}" title="${t('c.reveal')}">${esc(where(at))}</button><dl>${dd(t('col.size'), size(f.size), size(f0.size))}${d.dim ? dd(t('dim'), d.dim, i0.dim) : ''}${dd(t('col.made'), day(d.made || ''), day(i0.made || ''))}${dd(t('col.mod'), day(d.mod || ''), day(i0.mod || ''))}${vis ? dd(t('col.shot'), day(d.shot || ''), day(i0.shot || '')) : ''}</dl><div class="seg"><button data-a="dupkeep" data-v="${esc(f.path)}" aria-pressed="${!on}">${T('dup.keep')}</button><button data-a="dupdrop" data-v="${esc(f.path)}" aria-pressed="${on}">${T('c.trash')}</button></div></article>` }).join('')}</div>${g.files.length > 100 ? `<p class="help">${T('log.more', { n: 100 })}</p>` : ''}`;
}
/* 묶음마다 하나는 반드시 남깁니다 */
function dupLeave(g) { const d = dt().del; if (g.files.every(f => d.has(f.path))) d.delete(g.files[g.keep].path) }
async function dupTrash() {
  const x = dt(), l = dupDel(), photo = DU.photo; if (!l.length) return toast(t('dup.first')); if (await guarded(l.map(f => f.path))) return;
  ask(t('dup.bin'), `<p>${T('dup.askp', { n: num(l.length), s: size(l.reduce((a, f) => a + f.size, 0)) })}</p><div class="pickl">${l.slice(0, 200).map(f => `<label style="cursor:default"><span class="grow cut">${esc(base(f.path))}</span><span class="mute cut" title="${esc(f.path)}">${esc(where(parent(f.path)))}</span></label>`).join('')}</div>${l.length > 200 ? `<p class="help">${T('log.more', { n: 200 })}</p>` : ''}<p class="help">${T(photo ? 'dup.askhp' : 'dup.askh')}</p>${l.some(f => cloudy(f.path)) ? `<p class="help bad">${T('od.p', { n: num(l.filter(f => cloudy(f.path)).length) })}</p>` : ''}`, t('ndo', { n: num(l.length), do: t('dup.send') }), () => { invoke('dup_trash', { photo, paths: l.map(f => f.path) }).then(() => x.del.clear(), e => toast(reason(e))) });
}
const dupMenu = p => [{ w: 'c.open', icon: 'open', run: () => openFile(p) }, onlyOn([p], item('reveal')), '-', favItem([p]), ...grpItem([p]), tagItem([p]), onlyOn([p], protItem([p]))];
Object.assign(A, {
  duptab: v => goDupes(!!v), dupgo: v => onlyOn([v], item('reveal')).run(), dupstop: () => invoke('dup_stop', { photo: DU.photo }),
  dupon: v => { const c = cfg('dup'); if (v && !c.dirs.length) return dlgDup(); setCfg('dup', { ...c, on: !!v }); VIEWF.dupes(false) }, dupdirs: () => dlgDup(), dupout: v => { const dirs = cfg('dup').dirs.filter(p => p !== v); setCfg('dup', { on: dirs.length > 0, dirs }); VIEWF.dupes(false) },
  dptw: async p => { await chkTwist(DP, p); drawDp() }, dpck: v => { const k = low(v); DP.at.has(k) ? DP.at.delete(k) : DP.at.set(k, v); for (const q of [...DP.at.values()]) if (q !== v && within(q, v) && DP.at.has(k)) DP.at.delete(low(q)); drawDp() },
  dupfind: async () => { const x = dt(); if (x.state.run) return; const dirs = dupDirs(); if (cfg('dup').on && !dirs.length) return dlgDup(); try { await invoke('dup_find', { photo: DU.photo, dirs }); x.state = { run: true, done: 0, all: 0 }; VIEWF.dupes(false) } catch (e) { toast(t(e === 'noindex' ? 'dup.need' : 'w.other')) } },
  dupkeep: v => { dt().del.delete(v); VIEWF.dupes(false) }, dupdrop: v => { const d = dt().del, g = dupGroup(v); if (byProt(v)) return toast(t('prot.stop', { n: 1 })); d.add(v); if (g.files.every(f => d.has(f.path))) { d.delete(v); return toast(t('dup.one')) } VIEWF.dupes(false) },
  duppick: () => { const x = dt(); for (const g of x.groups || []) g.files.forEach((f, i) => i === g.keep || byProt(f.path) ? x.del.delete(f.path) : x.del.add(f.path)); VIEWF.dupes(false) }, dupclear: () => { dt().del.clear(); VIEWF.dupes(false) }, duptrash: () => dupTrash(),
});
const dupShow = r => { dt().at = +r.dataset.g; VIEWF.dupes(false) };
document.addEventListener('click', e => { const r = e.target.closest('#dupl tr[data-g]'); if (r) dupShow(r) });
document.addEventListener('dblclick', e => { const r = e.target.closest('[data-dc] .stage'); if (r) openFile(r.parentNode.dataset.dc) });
document.addEventListener('contextmenu', e => { const r = e.target.closest('[data-dc]'); if (r) popup(dupMenu(r.dataset.dc), e.clientX, e.clientY) });
document.addEventListener('keydown', e => { const r = e.target.closest?.('#dupl tr[data-g]'); if (!r) return; if (e.key === 'Enter') { e.preventDefault(); return dupShow(r) } const n = e.key === 'ArrowDown' ? r.nextElementSibling : e.key === 'ArrowUp' ? r.previousElementSibling : null; if (n) { e.preventDefault(); e.stopPropagation(); n.focus(); dupShow(n) } });

/* ---------- 두 폴더 나란히 보기: 누른 쪽이 S에 들어 있고, 다른 쪽은 P2에 둡니다. 선택은 한쪽에만 있습니다 ---------- */
const PK = ['path', 'back', 'q', 'sort', 'group', 'sel', 'cur', 'anchor', 'rows', 'start', 'count', 'dirs', 'files', 'size', 'max', 'err', 'seq', 'busy'];
let P2 = {}; S.pane = 0; S.dual = false; S.inText = false;
const left = () => S.dual && S.pane === 1 ? P2 : S;
const paneAt = n => $(`.pane[data-pane="${n}"]`);
function paneEl() {
  if (!S.dual || S.view !== 'files') return $('#main');
  if (!paneAt(0)) $('#main').innerHTML = '<div class="dual"><div class="pane" data-pane="0"></div><div class="pane" data-pane="1"></div></div><div class="foot" id="dfoot"></div>'; return paneAt(S.pane);
}
/* 상태와 함께 목록의 이름표도 바꿔, 나머지 기능은 언제나 누른 쪽의 #flist만 보면 됩니다 */
function flip() {
  const o = {}; for (const k of PK) { o[k] = S[k]; S[k] = P2[k] } P2 = o; S.pane = 1 - S.pane;
  for (const n of [0, 1]) for (const [a, b] of [['flist', 'flist2'], ['q', 'q2']]) { const el = paneAt(n)?.querySelector(`#${a},#${b}`); if (el) el.id = n === S.pane ? a : b }
}
const mark2 = () => $$('.pane').forEach(p => p.classList.toggle('act', +p.dataset.pane === S.pane));
/* 다른 쪽을 그립니다. 끝나면 바로 되돌립니다. fn 안에서는 기다리지 않습니다 */
function on2(fn) { if (!S.dual || S.view !== 'files') return; flip(); try { fn() } finally { flip() } mark2() }
function setPane(n) { if (!S.dual || S.pane === n) return; S.sel.clear(); S.cur = S.anchor = -1; markSel(); clearTimeout(qT); flip(); mark2(); drawTree(); drawStatus(); drawRibbon(); if (P2.busy) load2(); if (S.busy) load(true) }
async function load2() {
  if (!S.dual || S.view !== 'files') return; const n = 1 - S.pane, x = P2, seq = x.seq = ++SEQ, y = $('#flist2')?.scrollTop || 0, start = Math.max(0, Math.floor(y / ROW) - 15); let r = null, err = ''; x.busy = true;
  try { r = await invoke('open', { ask: { seq, pane: n, src: null, kind: '', path: x.path, query: x.q, key: x.sort[0] || '', asc: x.sort[1], month: x.group && !x.q, hidden: cfg('hidden'), shot: false, start } }); if (!r) return; await dirSizes(r.rows) } catch (e) { err = openErr(e) }
  if (!S.dual || S.view !== 'files') return; if (S.pane === n) { if (S.seq === seq) load(true); return } if (P2.seq !== seq) return; P2.busy = false;
  if (err === 'missing') { let p = P2.path; do p = parent(p); while (p && !driveOf(p)); if (p && p !== P2.path) { P2.path = p; return load2() } }
  on2(() => { Object.assign(S, opened(r, err, start)); drawMain(); paint(); $('#flist').scrollTop = y }); drawDfoot(); scroll2();
}
const scroll2 = oneRun(async () => {
  const l = $('#flist2'), x = P2, at = l && S.dual && missing(l, x); if (!at) return; const seq = x.seq, r = await invoke('rows', { seq, ...at }); if (!r || P2.seq !== seq) return;
  await dirSizes(r); if (P2.seq === seq) on2(() => { S.start = at.start; S.rows = r; paint() });
});
function setDual(on) {
  if (on === S.dual) return; if (!on) { setPane(0); S.dual = false; $('#main').innerHTML = ''; draw(); return }
  S.dual = true; S.pane = 0; S.sel.clear(); P2 = Object.fromEntries(PK.map(k => [k, S[k]])); Object.assign(P2, { back: [], q: '', sel: new Map(), rows: [], start: 0, count: 0, cur: -1, anchor: -1, sort: [...S.sort], group: false }); $('#main').innerHTML = ''; draw(); load(true); return load2();
}
function drawDfoot() {
  const el = $('#dfoot'); if (!el) return; const n = S.sel.size, eq = same(S.path, P2.path), ok = n > 0 && !eq && !P2.q; mark2();
  el.innerHTML = `<span class="mute cut grow">${ok ? esc(t('dual.to', { n: num(n), to: nameOf(P2.path) })) : t(eq ? 'dual.same' : 'dual.hint')}</span><button class="btn sm" data-a="dsend" data-v="copy" ${ok ? '' : 'disabled'}>${T('c.copyto.s', 0, 'copy')}</button><button class="btn sm" data-a="dsend" data-v="move" ${ok ? '' : 'disabled'}>${T('c.move.s', 0, S.pane ? 'left' : 'right')}</button>`;
}
const byPane = e => { const p = S.dual && e.target.closest?.('.pane'); if (p) setPane(+p.dataset.pane) };
addEventListener('pointerdown', byPane, true); addEventListener('focusin', byPane, true);
Object.assign(A, { dsend: v => { const l = [...S.sel.keys()]; if (l.length) send(v, l, P2.path) }, dswap: () => { const y = [$('#flist').scrollTop, $('#flist2').scrollTop]; S.pane = 1 - S.pane; draw(); $('#flist').scrollTop = y[0]; $('#flist2').scrollTop = y[1]; load(true).then(load2) } });

/* ---------- 문서 속 단어 ---------- */
const noText = () => ({ query: '', run: false, done: 0, all: 0, found: 0 }); let TX = noText(), txAt = 0, txN = 0;
const textOn = () => S.inText && S.view === 'files' && !S.dual && !!S.q && TX.query === S.q;
/* 검색어가 바뀔 때마다 부릅니다. 잠깐 멈췄을 때 읽기 시작합니다 */
let txT = 0;
function textGo() {
  clearTimeout(txT); const q = S.inText && S.view === 'files' && !S.dual ? S.q : ''; if (q && TX.query === q) return; if (TX.run) invoke('text_stop'); TX = noText(); if (!q) return;
  txT = setTimeout(async () => { if (S.q !== q || !S.inText) return; TX = { ...noText(), query: q, run: true }; txN = 0; txAt = Date.now(); drawStatus(); try { await invoke('text_find', { query: q, hidden: cfg('hidden') }) } catch { TX.run = false } }, 500);
}
function onText(v) { if (v.query !== TX.query) return; TX = v; if (S.view !== 'files' || S.dual || S.q !== v.query) return; if (v.found !== txN && (!v.run || Date.now() - txAt > 900)) { txN = v.found; txAt = Date.now(); load(true) } else drawStatus() }
const textBar = () => !S.inText || !S.q || S.dual ? '' : `<span class="num" id="txs">${TX.query !== S.q || TX.run && !TX.all ? t('text.wait') : t(TX.run ? 'text.run' : 'text.done', { a: num(TX.done), b: num(TX.all), n: num(TX.found) })}</span>`;
A.intext = () => { S.inText = !S.inText; textGo(); if (S.q) load(true); drawStatus() };

/* ---------- 정리 도우미 ---------- */
let CL = null;
async function dlgClean(tab) {
  CL = { tab, mon: '3', off: new Set(), l: null }; const my = CL; ask(t('clean.t'), '<div id="cl"></div>', '', () => { const l = clOn(), kind = CL.tab; invoke('clean_go', { kind, paths: l.map(x => x.path) }).catch(e => toast(reason(e))) }, 'primary', true); D.className = 'wide'; drawClean();
  try { my.l = await invoke('clean_list') } catch (e) { my.err = e } if (CL === my && $('#cl')) drawClean();
}
const clGet = (k = CL.tab) => (CL.l?.[k] || []).filter(x => k !== 'setup' || x.days >= CL.mon * 30), clOn = () => clGet().filter(x => !CL.off.has(x.path));
function drawClean() {
  const c = CL, l = clGet(), on = clOn(), y = $('#cl .pickl')?.scrollTop || 0, tabs = [['empty', 'clean.empty'], ['broken', 'clean.broken'], ['setup', 'clean.setup']];
  $('#cl').innerHTML = `${vtabs('cltab', tabs.map(([k, w]) => [k, w, c.tab === k, c.l ? ' ' + num(clGet(k).length) : '']))}${c.tab === 'setup' ? `<label class="fld" style="max-width:240px">${T('clean.age')}<select class="inp" id="clmon">${[1, 3, 6, 12].map(m => `<option value="${m}" ${+c.mon === m ? 'selected' : ''}>${t(`clean.m${m}`)}</option>`).join('')}</select></label>` : `<p class="mute">${T(c.tab === 'empty' ? 'clean.emptyp' : 'clean.brokenp')}</p>`}` + (c.err ? `<div class="empty" style="padding:28px"><b>${T(c.err === 'noindex' ? 'dup.need' : 'w.other')}</b></div>` : !c.l ? `<div class="empty" style="padding:28px"><b>${T('clean.look')}</b></div>` : l.length ? `<div class="pickl" style="max-height:300px">${l.slice(0, 1000).map(x => `<label><input type="checkbox" data-a="clck" data-v="${esc(x.path)}" ${c.off.has(x.path) ? '' : 'checked'}>${ic(c.tab === 'empty' ? 'folder' : c.tab === 'broken' ? 'link' : 'app')}<span class="grow cut">${esc(base(x.path))}<small class="cut" title="${esc(x.path)}">${esc(where(parent(x.path)))}</small></span><span class="mute cut" style="font-weight:400;font-size:13px;max-width:45%" title="${esc(x.to || '')}">${esc(c.tab === 'empty' ? t('clean.is') : c.tab === 'broken' ? t('clean.to', { p: x.to }) : t('clean.ago', { s: size(x.size), n: num(Math.floor(x.days / 30)) }))}</span></label>`).join('')}</div>${l.length > 1000 ? `<p class="help">${T('log.more', { n: num(1000) })}</p>` : ''}<div class="row"><button class="btn sm quiet" data-a="clall">${T(on.length ? 'nosel' : 'selectall')}</button></div>${on.some(x => cloudy(x.path)) ? `<p class="help bad">${T('od.p', { n: num(on.filter(x => cloudy(x.path)).length) })}</p>` : ''}` : `<div class="empty" style="padding:28px"><b>${T('clean.none')}</b></div>`);
  const p = $('#cl .pickl'); if (p) p.scrollTop = y; const b = D.querySelector('[data-a=ok]'); b.disabled = !on.length; b.innerHTML = doT(on.length, 'dup.send');
}
Object.assign(A, { cltab: v => { CL.tab = v; drawClean() }, clck: v => { CL.off.has(v) ? CL.off.delete(v) : CL.off.add(v); drawClean() }, clall: () => { const on = clOn(); if (on.length) on.forEach(x => CL.off.add(x.path)); else clGet().forEach(x => CL.off.delete(x.path)); drawClean() } });
D.addEventListener('change', e => { if (e.target.id === 'clmon') { CL.mon = e.target.value; drawClean() } });
