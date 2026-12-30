'use strict';
/* 파일 작업의 화면: 묻는 창, 작업 창, 휴지통, 보호 목록, 작업 기록, 끌어서 옮기기. 실제 일은 모두 job_add 하나로 보냅니다 */

/* ---------- 고른 항목 ---------- */
let only = null; // 폴더 나무에서 우클릭한 폴더처럼, 선택과 다른 대상
const targets = () => only || [...S.sel.keys()];
const onlyOn = (paths, it) => ({ ...it, run: () => { only = paths; try { it.run() } finally { only = null } } });
const need = fn => () => { const l = targets(); return l.length ? fn(l) : toast(t('pickfirst')) };
const byProt = p => S.prot.find(x => within(p, x));
const toProts = [() => t('prot.show'), () => go('prots')];
async function guarded(l) { const b = await invoke('blocked', { paths: l }); if (b.length) toast(t('prot.stop', { n: num(b.length) }), toProts[0](), toProts[1]); return b.length > 0 }
const it1 = p => ({ from: p }), nameList = (l, n = l.length) => n > 1 ? t('andmore', { name: base(l[0]), n: num(n - 1) }) : base(l[0]);
const waits = {};
/* 작업을 보내고, 끝나면 요약을 돌려줍니다 */
const early = {};
async function job(ask) { try { const id = await invoke('job_add', { ask }); return early[id] || await new Promise(r => waits[id] = r) } catch (e) { toast(reason(e)); return null } }
const reason = w => { const k = String(w).split(' ')[0]; return KO['w.' + k] ? t('w.' + k) : t('w.other') };

/* ---------- 묻는 창 ---------- */
let okFn = null;
function ask(title, html, ok, fn, cls = 'primary', off) { okFn = fn; dlg(title, `${html}<div class="end"><span class="grow"></span><button class="btn" data-a="dclose">${T('cancel')}</button><button class="btn ${cls}" data-a="ok" ${off ? 'disabled' : ''}>${ok}</button></div>`) }
const BADNAME = /[\\/:*?"<>|\u0000-\u001f]/;
function askName(title, val, ok, fn, stem) {
  ask(title, `<input class="inp" id="nm" value="${esc(val)}" maxlength="255" autocomplete="off" spellcheck="false" aria-label="${esc(title)}"><p class="help bad" id="nmbad" style="min-height:20px"></p>`, ok, () => { const v = $('#nm').value.trim().replace(/[. ]+$/, ''); if (!v || BADNAME.test(v)) { $('#nmbad').textContent = t('w.badname'); return false } fn(v) });
  const i = $('#nm'), d = stem ? val.lastIndexOf('.') : -1; i.focus(); i.setSelectionRange(0, d > 0 ? d : val.length); i.oninput = () => $('#nmbad').textContent = BADNAME.test(i.value) ? t('w.badname') : '';
}
D.addEventListener('keydown', e => { if (e.key === 'Enter' && !e.isComposing && e.target.id === 'nm') { e.preventDefault(); D.querySelector('[data-a=ok]:not(:disabled)')?.click() } });
A.ok = () => { const r = okFn?.(); if (r !== false) D.close() };

const newFolder = () => { if (S.view !== 'files') go('files'); const at = S.path; askName(t('c.newfolder'), t('newfolder.n'), T('make'), async v => { const s = await job({ kind: 'mkdir', items: [it1(at)], name: v }); if (s?.state === 'done') select([at.replace(/[\\/]+$/, '') + SEP(at) + v]) }) };
const rename1 = need(async l => {
  if (l.length > 1) return dlgRename(); if (await guarded(l)) return; const p = l[0], r = S.rows.find(r => r.path === p), dir = r ? r.dir : S.sel.get(p)?.[1] === 'folder' || !S.sel.has(p), was = base(p);
  askName(t('c.rename1'), was, T('c.rename1.s'), async v => { if (v === was) return; const s = await job({ kind: 'rename', items: [it1(p)], name: v }); if (s?.state === 'done') select([s.to]) }, !dir);
});
async function select(paths) { if (!isList()) return; const k = (await invoke('keys', { seq: S.seq, from: 0, to: MAX }) || []).filter(k => paths.some(p => same(p, k[1]))); if (!k.length) return; S.sel.clear(); k.forEach(([, p, s, kind]) => S.sel.set(p, [s, kind])); S.cur = S.anchor = k[0][0]; const l = $('#flist'), y = S.cur * ROW; if (y < l.scrollTop || y > l.scrollTop + l.clientHeight - 80) l.scrollTop = Math.max(0, y - l.clientHeight / 2); await scrolled(); after() }

/* 대상 폴더 고르기 */
let P = null;
const isTop = p => S.drives.some(d => same(d.path, p));
function pickTree() {
  const el = $('#pt'); if (!el) return; const y = el.scrollTop; let hit = false;
  const row = (p, k, name) => { const cur = !hit && k === low(P.to); if (cur) hit = true; return { cls: cur ? ' cur' : '', html: `<button class="nm" data-a="pto" data-v="${esc(p)}">${name}</button>` } };
  el.innerHTML = dirTree(P.open, 'ptw', row, S.drives.filter(d => d.kind !== 'cd')); el.scrollTop = y; $('#ptn').textContent = where(P.to); const b = D.querySelector('[data-a=ok]'); if (b) b.disabled = P.move && P.items.every(p => same(parent(p), P.to)) || P.items.some(p => within(P.to, p));
}
async function pickOpen(p) { for (const [, at] of crumbs(p)) { P.open.set(low(at), at); if (!S.kids[low(at)]) await readKids(at) } }
A.ptw = async p => { const k = low(p); if (P.open.has(k)) P.open.delete(k); else { P.open.set(k, p); if (!S.kids[k]) await readKids(p) } pickTree() };
A.pto = p => { P.to = p; pickTree() };
A.ptnew = () => { $('#ptnew').innerHTML = `<input class="inp grow" id="ptin" value="${esc(t('newfolder.n'))}" maxlength="255"><button class="btn" data-a="ptmake">${T('make')}</button>`; $('#ptin').select(); $('#ptin').onkeydown = e => { if (e.key === 'Enter' && !e.isComposing) { e.preventDefault(); A.ptmake() } } };
A.ptmake = async () => { const v = $('#ptin').value.trim(), at = P.to; if (!v || BADNAME.test(v)) return toast(t('w.badname')); const s = await job({ kind: 'mkdir', items: [it1(at)], name: v }); if (s?.state !== 'done' || !$('#pt')) return; S.kids[low(at)] = null; await readKids(at); P.open.set(low(at), at); P.to = at.replace(/[\\/]+$/, '') + SEP(at) + v; $('#ptnew').innerHTML = `<button class="btn sm" data-a="ptnew">${T('c.newfolder', 0, 'newfolder')}</button>`; pickTree() };
const CLASH = label => `<label class="fld">${label ? t('clash.t') : ''}<select class="inp" id="clash" aria-label="${t('clash.t')}">${['both', 'over', 'skip'].map(k => `<option value="${k}">${t('clash.' + k)}</option>`).join('')}</select></label>`;
const dlgTo = move => need(async l => {
  if (move && await guarded(l)) return; const last = cfg('lastTo'); P = { items: l, move, open: new Map(), to: last && driveOf(last) ? last : S.path };
  ask(t(move ? 'to.move' : 'to.copy'), `<p class="mute">${esc(nameList(l))}</p><h2>${T('to.t')}</h2><div class="pickl ptree" id="pt"></div><div class="row" id="ptnew"><button class="btn sm" data-a="ptnew">${T('c.newfolder', 0, 'newfolder')}</button></div><p class="help num" id="ptn"></p>${CLASH(true)}${move && l.some(cloudy) ? `<p class="help">${T('to.cloud')}</p>` : ''}`, doT(l.length, move ? 'c.move.s' : 'c.copyto.s'), () => { const to = P.to, clash = $('#clash').value; setCfg('lastTo', to); if (move) S.sel.clear(); job({ kind: move ? 'move' : 'copy', items: l.map(it1), to, clash }) });
  await pickOpen(P.to); pickTree(); $('#pt .cur')?.scrollIntoView({ block: 'center' });
});
/* 붙여넣기와 끌어서 놓기: 이름이 겹칠 때만 묻습니다 */
async function send(kind, l, to) {
  if (kind === 'move') { l = l.filter(p => !same(parent(p), to)); if (!l.length) return; if (await guarded(l)) return } if (l.some(p => within(to, p))) { toast(t('w.inside')); return }
  const c = await invoke('clashes', { paths: l, to }), go = clash => { if (kind === 'move') l.forEach(p => S.sel.delete(p)); return job({ kind, items: l.map(it1), to, clash, name: '' }) };
  if (!c.length) return go('both');
  return new Promise(r => { let done = false; ask(t('clash.t'), `<p>${T('clash.p', { to: esc(nameOf(to)), n: num(c.length) })}</p><div class="plist">${c.slice(0, 50).map(n => `<div>${ic('file')}<span class="cut grow">${esc(n)}</span></div>`).join('')}</div>${CLASH()}<p class="help">${T('clash.h')}</p>`, T(kind === 'move' ? 'c.move.s' : 'c.copyto.s'), () => { done = true; r(go($('#clash').value)) }); D.addEventListener('close', () => done || r(null), { once: true }) });
}
const clip = cut => need(async l => { if (cut && await guarded(l)) return; try { await invoke('clip_set', { paths: l, cut }); S.cut = new Set(cut ? l : []); markSel(); toast(t(cut ? 'clip.cut' : 'clip.copy', { n: num(l.length) })) } catch (e) { toast(reason(e)) } });
async function paste() {
  if (S.view !== 'files') return toast(t('clip.where'));
  const c = await invoke('clip_get'), to = S.path; if (!c) return toast(t('clip.none')); const [l, cut] = c;
  const r = await send(cut ? 'move' : 'copy', l, to); if (cut && r && r.state === 'done') { S.cut = new Set(); invoke('clip_set', { paths: [], cut: false }).catch(() => { }) }
}

/* 삭제 */
let cloudQuiet = false;
const trash = need(async l => {
  if (await guarded(l)) return; const run = () => { l.forEach(p => S.sel.delete(p)); job({ kind: 'trash', items: l.map(it1) }) }, o = l.filter(cloudy); if (!o.length) return run();
  const on = (await invoke('about', { paths: o })).filter(x => x.online); if (!on.length && cloudQuiet) return run();
  ask(t('od.t'), `<div class="odw">${ic('cloudx')}<div><b>${T('od.b')}</b><p>${T('od.p', { n: num(o.length) })}</p></div></div>${on.length ? `<h2>${T('od.on', { n: num(on.length) })}</h2><div class="plist">${on.slice(0, 100).map(f => `<div>${ic('cloud')}<span class="grow cut">${esc(f.name)}</span><span class="mute num">${size(f.size || 0)}</span></div>`).join('')}</div><p class="help">${T('od.onp')}</p>` : `<label class="ck"><input type="checkbox" id="odq">${T('od.q')}</label>`}<p class="help">${T('od.tip')}</p>`, T('c.trash'), () => { if ($('#odq')?.checked) cloudQuiet = true; run() }, 'danger');
});
const purge = need(async l => { if (await guarded(l)) return; ask(t('c.purge').replace(/\.{3}$/, ''), `<p>${esc(nameList(l))}</p><p>${T('purge.p', { n: num(l.length) })}</p>${l.some(cloudy) ? `<p class="help bad">${T('purge.od')}</p>` : ''}`, T('purge.ok'), () => { l.forEach(p => S.sel.delete(p)); job({ kind: 'purge', items: l.map(it1) }) }, 'danger') });
async function undo(redo) { try { const s = await invoke('job_undo', { id: null, redo }); if (!s) toast(t(redo ? 'redo.none' : 'undo.none')) } catch (e) { toast(reason(e)) } }
async function protect(l, on) {
  const cover = on && l.filter(p => S.prot.some(x => within(p, x) && !same(p, x))); if (on && cover.length === l.length) return toast(t('prot.in', { n: nameOf(byProt(l[0])) }), toProts[0](), toProts[1]);
  try { S.prot = await invoke('prot_set', on ? { add: l.filter(p => !cover.includes(p)), remove: [] } : { add: [], remove: l }); toast(t(on ? 'prot.added' : 'prot.removed', { n: num(l.length) }), on ? toProts[0]() : t('c.undo'), on ? toProts[1] : () => protect(l, true)); isList() ? (paint(), drawTree(), drawSide()) : draw() } catch (e) { toast(reason(e)) }
}
const allProt = l => l.length > 0 && l.every(p => S.prot.some(x => same(x, p)));
const doProtect = need(l => protect(l, !allProt(l)));
const doLink = need(l => job({ kind: 'link', items: l.map(it1), to: S.view === 'files' && !S.q ? S.path : parent(l[0]), name: t('sfx.link') }));
const doDup = need(async l => { const s = await job({ kind: 'dup', items: l.map(it1), name: t('sfx.dup') }); return s });

/* ---------- 작업 창 ---------- */
S.jobs = []; S.prot = []; S.cut = new Set(); S.bin = []; S.bsel = new Set(); S.logs = []; let jopen = false, jshut = false, jsince = 0;
const JIC = { move: 'move', copy: 'copy', dup: 'dup', rename: 'rename', mkdir: 'newfolder', link: 'link', trash: 'trash', purge: 'purge', restore: 'restore', binpurge: 'purge', undo: 'undo', sync: 'compare', zip: 'zip', unzip: 'zip', merge: 'pdf', split: 'pdf', convert: 'convert' };
const isLive = j => ['run', 'wait', 'pause'].includes(j.state);
const jobName = s => { const b = s.base || s, n = b.name ? (b.n > 1 ? t('andmore', { name: b.name, n: num(b.n - 1) }) : b.name) : t('count', { n: num(b.n) }); return (s.base ? t(s.base.redo ? 'c.redo' : 'c.undo') + ': ' : '') + `${t('j.' + b.kind)} ${n}` };
const pct = j => j.all ? Math.min(100, j.bytes / j.all * 100) : j.total ? Math.min(100, j.at / j.total * 100) : 0;
const jobText = j => j.state === 'part' ? t('j.bad', { n: num(j.bad) }) : `${num(j.at)}/${num(j.total || j.n)}, ${Math.floor(pct(j))}%, ${j.state === 'run' ? j.now : t('js.' + j.state)}`;
function drawJobs() {
  const el = $('#jobs'); el.hidden = !jopen; if (!jopen) return; const live = S.jobs.filter(isLive), paused = live.length && live.every(j => j.state === 'pause'), y = el.querySelector('.jl')?.scrollTop || 0;
  const sig = JSON.stringify(S.jobs.map(j => [j.id, j.state, j.bad])); if (el.dataset.sig === sig && !el.dataset.lang?.startsWith('!')) { for (const j of S.jobs) { const b = el.querySelector(`[data-job="${j.id}"]`), i = b?.querySelector('.pb i'); if (i) i.style.width = pct(j) + '%'; if (b) b.querySelector('.jn').textContent = jobText(j) } return } el.dataset.sig = sig;
  el.innerHTML = `<header><b class="grow">${live.length ? t(paused ? 'jobs.paused' : 'jobs.live', { n: num(live.length) }) : t('jobs.t')}</b>${live.length ? `<button class="btn sm quiet" data-a="jall" data-v="${paused ? 'resume' : 'pause'}">${T(paused ? 'jobs.go' : 'jobs.stop')}</button>` : ''}<button class="ib" data-a="jhide" title="${t('jobs.hide')}">${ic('min')}</button></header><div class="jl">${S.jobs.map((j, i) => { const on = isLive(j), b = (a, icon, k, v = j.id) => `<button class="ib" data-a="${a}" data-v="${v}" title="${t(k)}" aria-label="${esc(jobName(j))} ${t(k)}">${ic(icon)}</button>`; return `<div class="jb" data-job="${j.id}"><div class="row">${ic(JIC[(j.base || j).kind])}<b class="cut grow" title="${esc(jobName(j))}">${esc(jobName(j))}</b>${on && i ? b('jdo', 'up', 'jobs.first', 'first|' + j.id) : ''}${on ? b('jdo', j.state === 'pause' ? 'play' : 'pause', j.state === 'pause' ? 'resume' : 'pause', (j.state === 'pause' ? 'resume|' : 'pause|') + j.id) : ''}${b('jdo', 'x', on ? 'cancel' : 'jobs.drop', 'cancel|' + j.id)}</div>${j.state === 'part' ? '' : `<span class="pb"><i style="width:${pct(j)}%"></i></span>`}<div class="jn cut num${j.state === 'part' ? ' bad' : ' mute'}">${esc(jobText(j))}</div>${j.state === 'part' ? `<ul>${j.fails.map(f => `<li><span class="cut" title="${esc(f.path)}">${esc(base(f.path))}</span><small>${esc(reason(f.why))}</small></li>`).join('')}</ul>${j.fails.some(f => f.why.startsWith('inuse')) ? `<button class="btn sm quiet" data-a="iuwho" data-v="${j.id}">${T('iu.who', 0, 'lock')}</button>` : ''}<div class="row"><button class="btn sm primary" data-a="jdo" data-v="retry|${j.id}">${T('up.again', 0, 'refresh')}</button><button class="btn sm" data-a="jdo" data-v="cancel|${j.id}">${T('jobs.skip')}</button></div>` : ''}</div>` }).join('') || `<p class="mute" style="padding:4px 14px 14px;margin:0">${T('jobs.none')}</p>`}</div>`;
  el.querySelector('.jl').scrollTop = y;
}
const jobChip = () => { const l = S.jobs.filter(isLive), j = l.find(x => x.state === 'run') || l[0], bad = S.jobs.some(j => j.state === 'part'); return j ? `<button class="jc" data-a="jshow"><span>${T('jobs.chip', { n: num(l.length) })}</span><span class="pb"><i style="width:${pct(j)}%"></i></span><span class="num">${Math.floor(pct(j))}%</span></button>` : bad ? `<button class="jc bad" data-a="jshow">${T('jobs.badchip')}</button>` : '' };
/* 금방 끝나는 작업에는 창을 띄우지 않습니다 */
function onJobs(l) {
  S.jobs = l; const live = l.some(isLive); if (!live) { jsince = 0; jshut = false; if (!l.length) jopen = false } else { jsince ||= Date.now(); if (Date.now() - jsince > 700 && !jshut) jopen = true }
  drawJobs(); drawStatus();
}
let bustle = 0;
async function onDone(s) {
  const b = s.base || s, dir = s.to && ['move', 'copy'].includes(s.kind) ? nameOf(s.to) : '';
  if (s.auto) { if (s.state === 'part') jopen = true } // 자동 작업은 auto-done에서 한 번만 알립니다
  else if (s.state === 'part') { jopen = true; toast(t('t.part', { n: num(s.bad) }), t('jobs.see'), () => { jopen = true; drawJobs() }) }
  else if (s.state === 'cancel') toast(t(s.can ? 't.cancel' : 't.cancel0', { n: num(s.done) }), s.can ? t('c.undo') : '', () => undo(false));
  else if (s.base) toast(t(s.base.redo ? 't.redo' : 't.undo', { n: jobName({ ...b, base: null }) }), t(s.base.redo ? 'c.undo' : 'c.redo'), () => undo(!s.base.redo));
  else if (s.kind !== 'mkdir' && (s.kind !== 'rename' || s.n > 1)) toast((s.done - s.skipped > 0 || !s.skipped ? t('t.' + s.kind, { n: num(s.done - s.skipped), to: dir }) : '') + (s.skipped ? ' ' + t('t.skipped', { n: num(s.skipped) }) : ''), s.can ? t('c.undo') : '', () => undo(false));
  // 여러 작업이 잇달아 끝나면 마지막에 한 번만 다시 읽습니다.
  const my = ++bustle; await new Promise(r => setTimeout(r, 40)); if (my !== bustle) { } else if (S.view === 'files') { await refresh(); if (S.err === 'missing') { let p = S.path; do p = parent(p); while (p && !driveOf(p)); await openDir(p || home(), false) } } else if (isList()) await load(true); else if (['trash', 'logs', 'prots', 'usage', 'dupes', 'compare'].includes(S.view)) VIEWF[S.view]();
  if (waits[s.id]) { waits[s.id](s); delete waits[s.id] } else { early[s.id] = s; setTimeout(() => delete early[s.id], 5000) }
}
Object.assign(A, {
  jhide: () => { jopen = false; jshut = true; drawJobs() }, jshow: () => { jopen = !jopen; jshut = !jopen; $('#jobs').dataset.sig = ''; drawJobs() }, jall: async v => onJobs(await invoke('job_do', { what: v, id: null })),
  jdo: async v => { const [what, id] = v.split('|'); try { onJobs(await invoke('job_do', { what, id: +id })) } catch (e) { toast(reason(e)) } },
});

/* ---------- 표가 있는 화면 ---------- */
const TS = { trash: ['at', false], prots: ['name', true], logs: ['id', false] };
const page = (h, top, list, foot = '') => { const y = $('#vlist')?.scrollTop || 0; $('#main').innerHTML = `${h === 'usage' ? usageHead() : `<div class="head"><h1>${h}</h1></div>`}${top}<div class="list" id="vlist" tabindex="0" style="border-top:${top ? 0 : 1}px solid var(--line)">${list}</div>${foot ? `<div class="foot">${foot}</div>` : ''}`; $('#vlist').scrollTop = y };
/* 표의 부분들: 묶음이 있는 스냅샷 표도 같은 것을 씁니다 */
const tWidth = cols => cols.reduce((n, c) => n + (c.w || c.min || 220), 0);
const tHead = (id, cols) => { const [k, asc] = TS[id]; return `<colgroup>${cols.map(c => `<col${c.w ? ` style="width:${c.w}px"` : ''}>`).join('')}</colgroup><thead><tr>${cols.map(c => c.head != null ? `<th class="c">${c.head}</th>` : `<th class="${c.n ? 'n' : ''}"><button data-a="tsort" data-v="${id}|${c.k}">${c.t}${tri(k === c.k ? (asc ? 1 : -1) : 0)}</button></th>`).join('')}</tr></thead>` };
const tSort = (id, cols, rows) => { const [k, asc] = TS[id], c = cols.find(c => c.k === k); if (!c) return rows; const val = c.v || (r => r[k]), e = v => v == null || v === ''; return [...rows].sort((a, b) => { const x = val(a), y = val(b); return e(x) || e(y) ? e(x) - e(y) : (typeof x === 'string' ? x.localeCompare(y, undefined, { numeric: true }) : x - y) * (asc ? 1 : -1) }) };
const tCells = (cols, r, g) => cols.map(c => `<td class="${c.n ? 'n' : ''}${c.head != null ? 'c' : ''}">${c.f ? c.f(r, g) : esc(r[c.k])}</td>`).join('');
const table = (id, cols, rows, attr) => `<table style="min-width:${tWidth(cols)}px">${tHead(id, cols)}<tbody>${tSort(id, cols, rows).slice(0, 3000).map(r => `<tr class="r" ${attr(r)}>${tCells(cols, r)}</tr>`).join('')}</tbody></table>`;
A.tsort = v => { const [id, k] = v.split('|'), s = TS[id]; TS[id] = [k, s[0] === k ? !s[1] : true]; VIEWF[id](false) };
const ck = (a, v, on, n) => `<input type="checkbox" data-a="${a}" data-v="${esc(v)}" aria-label="${esc(t('selectit', { n }))}" ${on ? 'checked' : ''}>`;
const fname = (n, kind) => `<span class="fn">${ic(FIC[kind] || 'file')}<b class="cut" title="${esc(n)}">${esc(n)}</b></span>`;
const cntT = (n, k, icon) => room(s => (n ? s('count', { n: num(n) }) + ' ' : '') + s(k), icon), doT = (n, k) => room(s => s('ndo', { n: num(n), do: s(k) }));
const cnt = (n, k) => (n ? t('count', { n: num(n) }) + ' ' : '') + t(k);
const VIEWF = {
  async trash(read = true) {
    if (read) { S.bin = await invoke('bin_list'); if (S.view !== 'trash') return } const l = S.bin, n = (S.bsel = new Set([...S.bsel].filter(p => l.some(x => x.bin === p)))).size;
    page(t('v.trash'), `<div class="bar"><button class="btn sm primary" data-a="binback" ${n ? '' : 'disabled'}>${cntT(n, 'bin.back', 'restore')}</button><button class="btn sm danger" data-a="binkill" ${n ? '' : 'disabled'}>${T('purge.ok')}</button><span class="grow"></span><span class="mute num">${t('count', { n: num(l.length) })}, ${size(l.reduce((a, x) => a + x.size, 0))}</span><button class="btn sm" data-a="binall" ${l.length ? '' : 'disabled'}>${T('bin.empty')}</button></div>`,
      l.length ? table('trash', [{ k: 'ck', w: 40, head: `<input type="checkbox" data-a="binck" data-v="*" aria-label="${t('selectall')}" ${n === l.length ? 'checked' : ''}>`, f: x => ck('binck', x.bin, S.bsel.has(x.bin), x.name) }, { k: 'name', t: t('col.name'), f: x => fname(x.name, x.kind) }, { k: 'from', t: t('bin.from'), w: 240, f: x => `<span title="${esc(x.from)}">${esc(where(x.from))}</span>` }, { k: 'at', t: t('bin.at'), w: 150 }, { k: 'typ', t: t('col.type'), w: 118 }, { k: 'size', t: t('col.size'), w: 88, n: 1, f: x => size(x.size) }], l, x => `data-bin="${esc(x.bin)}" aria-selected="${S.bsel.has(x.bin)}"`) : `<div class="empty"><b>${T('bin.none')}</b>${T('bin.nonep')}</div>`);
  },
  async prots(read = true) {
    if (read) { S.pinfo = await invoke('about', { paths: S.prot }); if (S.view !== 'prots') return } const l = S.pinfo, n = (S.psel = new Set([...S.psel || []].filter(p => l.some(x => x.path === p)))).size;
    page(t('v.prots'), `<div class="bar"><button class="btn sm primary" data-a="protadd">${T('prot.add', 0, 'plus')}</button><button class="btn sm" data-a="protsel" ${n ? '' : 'disabled'}>${cntT(n, 'prot.off')}</button><span class="grow"></span><span class="mute num">${T('prot.n', { d: num(l.filter(x => x.dir).length), f: num(l.filter(x => !x.dir).length) })}</span></div>`,
      l.length ? table('prots', [{ k: 'ck', w: 40, head: `<input type="checkbox" data-a="protck" data-v="*" aria-label="${t('selectall')}" ${n === l.length ? 'checked' : ''}>`, f: x => ck('protck', x.path, S.psel.has(x.path), x.name) }, { k: 'name', t: t('col.name'), f: x => fname(nameOf(x.path), x.kind) }, { k: 'path', t: t('col.path'), w: 230, f: x => x.gone ? `<span class="bad">${T('w.missing')}</span>` : parent(x.path) ? `<button class="lnk cut" data-a="dir" data-v="${esc(parent(x.path))}">${esc(where(parent(x.path)))}</button>` : '' }, { k: 'range', t: t('prot.range'), w: 226, v: x => x.dir ? 0 : 1, f: x => x.gone ? '' : t(x.dir ? x.files != null ? 'prot.deepn' : 'prot.deep' : 'prot.one', { n: num(x.files || 0) }) }, { k: 'typ', t: t('col.type'), w: 118 }, { k: 'size', t: t('col.size'), w: 88, n: 1, f: x => x.size == null ? '' : size(x.size) }, { k: 'un', w: 56, head: '', f: x => `<button class="ib lk" data-a="protoff" data-v="${esc(x.path)}" title="${t('prot.off')}">${ic('x')}</button>` }], l, x => `data-prot="${esc(x.path)}" aria-selected="${S.psel.has(x.path)}"`) : `<div class="empty"><b>${T('prot.none')}</b>${T('prot.nonep')}</div>`, t('prot.foot')); drawSide();
  },
  async logs(read = true) {
    if (read) { S.logs = await invoke('logs'); if (S.view !== 'logs') return }
    page(t('v.logs'), `<div class="bar"><span class="grow"></span><button class="btn sm" data-a="logclear" ${S.logs.length ? '' : 'disabled'}>${T('log.clear')}</button></div>`,
      S.logs.length ? table('logs', [{ k: 'id', t: t('log.at'), w: 160, f: s => s.at }, { k: 'name', t: t('log.do'), v: jobName, f: s => `<span class="fn">${ic(JIC[(s.base || s).kind])}<b class="cut" title="${esc(jobName(s))}">${esc(jobName(s))}</b>${s.auto ? `<small class="mute cut">${T('au.by', { n: esc(s.auto) })}</small>` : ''}</span>` }, { k: 'to', t: t('to.t'), w: 220, f: s => s.to && ['move', 'copy', 'sync', 'zip', 'unzip', 'merge', 'split', 'convert'].includes((s.base || s).kind) ? `<span title="${esc(s.to)}">${esc(where(s.to))}</span>` : '' }, { k: 'n', t: t('log.n'), w: 80, n: 1, v: s => (s.base || s).n, f: s => num((s.base || s).n) }, { k: 'state', t: t('log.r'), w: 150, f: s => `<span class="${['part', 'cut'].includes(s.state) ? 'bad' : ''}">${s.undone ? t('log.undone') : t('log.' + s.state, { n: num(s.bad) })}</span>` }], S.logs, s => `data-log="${s.id}"`) : `<div class="empty"><b>${T('log.none')}</b>${T('log.nonep')}</div>`, S.logs.length ? t('log.foot') : '');
  },
};
Object.assign(A, {
  binck: v => { const all = S.bin.map(x => x.bin); v === '*' ? S.bsel = new Set(S.bsel.size === all.length ? [] : all) : S.bsel.has(v) ? S.bsel.delete(v) : S.bsel.add(v); VIEWF.trash(false) },
  binback: () => job({ kind: 'restore', items: [...S.bsel].map(it1) }), binkill: () => binKill([...S.bsel]), binall: () => binKill(S.bin.map(x => x.bin), true),
  protck: v => { v === '*' ? S.psel = new Set(S.psel.size === S.prot.length ? [] : S.prot) : S.psel.has(v) ? S.psel.delete(v) : S.psel.add(v); VIEWF.prots(false) },
  protoff: v => protect([v], false), protsel: () => protect([...S.psel], false), protadd: () => dlgProt(),
  logclear: () => ask(t('log.clear'), `<p>${T('log.clearp')}</p>`, T('log.clear'), async () => { try { await invoke('logs_clear') } catch { return toast(t('log.busy')) } VIEWF.logs() }, 'danger'),
  logundo: async v => { D.close(); try { if (!await invoke('job_undo', { id: +v, redo: false })) toast(t('undo.none')) } catch (e) { toast(reason(e)) } },
});
/* 보호 목록의 줄을 한 번 클릭하면 선택하고, 두 번 클릭하면 엽니다. 줄을 새로 만들면 두 번 클릭이 끊겨 표시만 바꿉니다. */
document.addEventListener('click', e => {
  const r = e.target.closest('tr[data-prot]'); if (!r || e.target.closest('button,input')) return; const p = r.dataset.prot; if (e.ctrlKey) S.psel.has(p) ? S.psel.delete(p) : S.psel.add(p); else S.psel = new Set([p]);
  for (const x of $$('tr[data-prot]')) { const on = S.psel.has(x.dataset.prot); x.setAttribute('aria-selected', on); x.querySelector('input').checked = on } const b = $('[data-a=protsel]'), n = S.psel.size; b.disabled = !n; b.innerHTML = cntT(n, 'prot.off'); $('[data-a=protck][data-v="*"]').checked = n === S.pinfo.length; drawSide();
});
document.addEventListener('dblclick', e => { const r = e.target.closest('tr[data-prot]'), x = r && !e.target.closest('button,input') && S.pinfo.find(x => x.path === r.dataset.prot); if (x && !x.gone) x.dir ? openDir(x.path) : openFile(x.path) });
const binKill = (l, all) => ask(t(all ? 'bin.empty' : 'purge.ok'), `<p>${T('bin.killp', { n: num(l.length) })}</p>`, T('purge.ok'), () => job({ kind: 'binpurge', items: l.map(it1) }), 'danger');
const STEP = s => ({ moved: () => [s.from, s.to], made: () => ['', s.path], dir: () => ['', s.path], rmdir: () => [s.path, ''], trashed: () => [s.from, t('v.trash')], restored: () => [t('v.trash'), s.to], purged: () => [s.path, ''] }[s.do]?.() || ['', '']);
async function dlgLog(id) {
  const s = S.logs.find(x => x.id === id), d = await invoke('log_steps', { id }); if (!s) return;
  dlg(esc(jobName(s)), `<p class="mute num">${s.auto ? esc(t('au.by', { n: s.auto })) + ', ' : ''}${s.at}, ${s.undone ? t('log.undone') : t('log.' + s.state, { n: num(s.bad) })}</p>${s.fails.length ? `<h2>${T('j.bad', { n: num(s.bad) })}</h2><div class="plist">${s.fails.map(f => `<div><span class="grow cut" title="${esc(f.path)}">${esc(base(f.path))}</span><span class="bad">${esc(reason(f.why))}</span></div>`).join('')}</div>` : ''}<h2>${T('log.steps', { n: num(d.n) })}</h2><div class="plist steps2" style="max-height:300px">${d.steps.map(x => { const [a, b] = STEP(x); return `<div><span class="cut" title="${esc(a)}">${esc(a)}</span>${ic('chev')}<span class="cut" title="${esc(b)}">${esc(b || t('log.gone'))}</span></div>` }).join('')}</div>${d.n > d.steps.length ? `<p class="help">${T('log.more', { n: num(d.steps.length) })}</p>` : ''}<div class="end"><span class="grow"></span>${s.can && !s.undone ? `<button class="btn" data-a="logundo" data-v="${id}">${T('c.undo', 0, 'undo')}</button>` : ''}<button class="btn primary" data-a="dclose">${T('close')}</button></div>`, true);
}
/* 보호 항목 추가: 폴더를 옮겨 다니며 고릅니다 */
let G = null;
async function dlgProt() { G = { at: S.path || home(), on: new Set() }; ask(t('prot.add'), `<div class="row"><button class="ib" data-a="gup" title="${t('up')}">${ic('up')}</button><span class="cut grow" id="gat"></span></div><div class="pickl" id="gl" style="height:320px;max-height:320px"></div><p class="help">${T('prot.keep')}</p>`, T('make.add'), () => { const l = [...G.on]; protect(l.filter(p => !l.some(q => q !== p && within(p, q))), true).then(() => S.view === 'prots' && VIEWF.prots()) }, 'primary', true); gDraw() }
async function gDraw() {
  let l = [], bad = ''; try { l = await invoke('names', { path: G.at, hidden: cfg('hidden') }) } catch (e) { bad = reason(e) } if (!$('#gl')) return; const by = byProt(G.at) || [...G.on].find(p => within(G.at, p)), row = (p, n, icon, dir, sub) => { const d = byProt(p) || (by && p !== G.at); return `<div class="pi"><label class="grow row"><input type="checkbox" data-a="gck" data-v="${esc(p)}" ${d || G.on.has(p) ? 'checked' : ''} ${d ? 'disabled' : ''}>${ic(icon)}<span class="cut grow">${esc(n)}</span><small class="mute">${d ? T('prot.already') : sub}</small></label>${dir ? `<button class="ib" data-a="gin" data-v="${esc(p)}" title="${t('c.open')}">${ic('chev')}</button>` : '<span class="ib"></span>'}</div>` };
  $('#gat').textContent = where(G.at); $('#gl').innerHTML = (isTop(G.at) ? '' : row(G.at, nameOf(G.at), iconOf(G.at), false, T('prot.this'))) + (bad ? `<p class="bad">${esc(bad)}</p>` : l.map(x => row(x.path, x.name, FIC[x.kind] || 'file', x.dir, x.dir ? '' : size(x.size))).join('')); gOk();
}
const gOk = () => { const b = D.querySelector('[data-a=ok]'); b.disabled = !G.on.size; b.innerHTML = cntT(G.on.size, 'make.add') };
Object.assign(A, { gin: p => { G.at = p; gDraw() }, gup: () => { const p = parent(G.at); if (p) { G.at = p; gDraw() } }, gck: v => { G.on.has(v) ? G.on.delete(v) : G.on.add(v); v === G.at ? gDraw() : gOk() } });
document.addEventListener('dblclick', e => { const r = e.target.closest('[data-log]'); if (r) dlgLog(+r.dataset.log) });
document.addEventListener('click', e => { if (e.target.closest('[data-a],button,input')) return; const b = e.target.closest('[data-bin]'); if (b) A.binck(b.dataset.bin) });

/* ---------- 끌어서 옮기기: 폴더, 탐색 창, 탭, 경로에 놓습니다. Ctrl을 누르면 복사 ---------- */
let hold = null, holdT = 0;
function dropDir(e) { const pn = S.dual && e.target.closest?.('.pane'), far = pn && +pn.dataset.pane !== S.pane, r = e.target.closest?.('tr.r[data-i]'), n = e.target.closest?.('.node[data-d]'), f = e.target.closest?.('.ft'), c = e.target.closest?.('.crumb [data-v]'); const x = r && (far ? P2.rows[+r.dataset.i - P2.start] : rowAt(+r.dataset.i)); return x?.dir ? [r, x.path] : n ? [n, n.dataset.d] : f ? [f, tabPath(+f.dataset.ft)] : c ? [c, c.dataset.v] : pn ? [pn, far ? P2.path : S.path] : null }
const goodDrop = p => !drag.files.some(f => within(p, f)) && !drag.files.every(f => same(parent(f), p));
function dragFiles(e) {
  const tr = e.target.closest?.('tr.r[data-i]'), r = tr && rowAt(+tr.dataset.i); if (!r || r.month) return null; if (!S.sel.has(r.path)) { S.sel.clear(); put(r); S.anchor = S.cur = +tr.dataset.i; after() }
  const l = [...S.sel.keys()], g = document.createElement('div'); g.className = 'ghost'; g.textContent = l.length > 1 ? t('andmore', { name: r.name, n: num(l.length - 1) }) : r.name; $('#pop').append(g); e.dataTransfer.setDragImage(g, -12, -8); setTimeout(() => g.remove()); return { files: l };
}
function overFiles(e) {
  const d = dropDir(e), ok = d && goodDrop(d[1]), k = d && d[1] + (d[0].dataset.ft || d[0].dataset.d || ''); if (ok) d[0].classList.add('dropin'); e.dataTransfer.dropEffect = ok ? (e.ctrlKey ? 'copy' : 'move') : 'none';
  if (k !== hold) { hold = k; clearTimeout(holdT); if (d) holdT = setTimeout(() => { if (!drag?.files) return; if (d[0].dataset.ft) goTab(+d[0].dataset.ft); else if (d[0].dataset.d && !S.open.has(low(d[1]))) twist(d[1]) }, 800) }
}
function dropFiles(e) { const d = dropDir(e), l = drag.files; clearTimeout(holdT); hold = null; if (d && goodDrop(d[1])) send(e.ctrlKey ? 'copy' : 'move', l, d[1]) }

/* 창을 닫거나 끝낼 때 하고 있는 작업이 있으면 알립니다 */
const busyJobs = () => S.jobs.filter(isLive).length;
