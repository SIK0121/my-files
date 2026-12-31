'use strict';
/* 폴더 비교, 압축과 풀기, PDF, 형식 변환의 화면 */

/* ---------- 값을 바꾸면 결과가 바로 바뀌는 창. s의 값이 data-f로 적힌 칸과 이어집니다 ---------- */
let FM = null;
function form(title, s, view, go, act = {}) { FM = { title, s, view, go, act }; formDraw(true) }
function formDraw(open, soft) {
  const f = FM, v = f.view(f.s), was = !open && document.activeElement, k = was?.dataset?.f, at = k && was.type === 'text' ? was.selectionStart : null, y = [...D.querySelectorAll('.plist')].map(x => x.scrollTop);
  const body = `<div id="fm">${v.form}</div><div id="fmo">${v.out || ''}</div>`;
  if (open || !$('#fm')) ask(f.title, body, v.ok, () => f.go(f.s), 'primary', v.off); else { if (!soft) $('#fm').innerHTML = v.form; $('#fmo').innerHTML = v.out || ''; const b = D.querySelector('.end [data-a=ok]'); b.innerHTML = v.ok; b.disabled = !!v.off; D.querySelectorAll('.plist').forEach((x, i) => x.scrollTop = y[i] || 0) }
  if (soft) return;
  if (k) { const e = D.querySelector(`[data-f="${k}"]`); e?.focus(); if (at != null && e?.type === 'text') e.setSelectionRange(at, at) } else if (open) { const e = D.querySelector('input[type=text]'); e?.focus(); e?.select() }
}
D.addEventListener('input', e => { const k = e.target.dataset?.f; if (!k || !FM) return; if (k === 'where') return pickWhere(e.target.value); setAt(FM.s, k, e.target.type === 'checkbox' ? e.target.checked : e.target.value); formDraw(false, ['time', 'date'].includes(e.target.type) || 'soft' in e.target.dataset) });
/* "cond.0.v"처럼 안쪽 값도 씁니다 */
const setAt = (o, k, v) => { const p = k.split('.'), l = p.pop(); p.reduce((a, x) => a[x], o)[l] = v }, getAt = (o, k) => k.split('.').reduce((a, x) => a[x], o);
D.addEventListener('close', () => { if (!picking) FM = null });
D.addEventListener('keydown', e => { if (e.key === 'Enter' && !e.isComposing && e.target.matches('#fm input[type=text],#fm input[type=number]')) { e.preventDefault(); D.querySelector('.end [data-a=ok]:not(:disabled)')?.click() } });
const fTxt = (k, v, x = '') => `<input class="inp" data-f="${k}" ${x.includes('type=') ? '' : 'type="text" maxlength="250"'} value="${esc(v)}" autocomplete="off" spellcheck="false" ${x}>`;
const fSel = (k, l, v, x = '') => `<select class="inp" data-f="${k}" ${x}>${l.map(([a, b]) => `<option value="${esc(a)}" ${a === v ? 'selected' : ''}>${esc(b)}</option>`).join('')}</select>`;
const fSeg = (k, l, v) => `<div class="seg">${l.map(([a, b]) => `<button data-a="fset" data-v="${k}|${esc(a)}" aria-pressed="${a === v}">${b}</button>`).join('')}</div>`;
const fCk = (k, v, label) => `<label class="ck"><input type="checkbox" data-f="${k}" ${v ? 'checked' : ''}>${label}</label>`;
const fDir = (k, v, label) => `<div class="fld">${T(label)}<button class="pick" data-a="fdir" data-v="${k}" title="${esc(v)}">${ic('folder')}<span class="cut grow">${esc(where(v))}</span><span class="mute chg">${T('pick.change')}</span></button></div>`;
const rowsBox = (title, l, foot = '') => `<h2>${title}</h2><div class="plist">${l.slice(0, 200).map(([i, n, x, bad]) => `<div>${i}<span class="cut grow" title="${n}">${n}</span><span class="${bad ? 'bad' : 'mute'} num">${x}</span></div>`).join('')}</div>${l.length > 200 ? `<p class="help">${T('log.more', { n: 200 })}</p>` : ''}${foot}`;
const goodName = n => !!n && !BADNAME.test(n) && !/[. ]$/.test(n);
const splitExt = n => { const m = /\.tar\.gz$/i.exec(n), i = m ? m.index : n.lastIndexOf('.'); return i > 0 ? [n.slice(0, i), n.slice(i)] : [n, ''] };
const joinP = (a, b) => a.replace(/[\\/]+$/, '') + SEP(a) + b;
Object.assign(A, { fset: v => { const i = v.indexOf('|'); FM.s[v.slice(0, i)] = v.slice(i + 1); formDraw() }, fact: v => { const [k, ...a] = v.split('|'); FM.act[k](FM.s, ...a); if (D.open && FM) formDraw() }, fdir: k => { const f = FM; pickDir(t('to.t'), getAt(f.s, k), p => { setAt(f.s, k, p) }, () => { FM = f; formDraw(true) }) } });

/* 폴더 하나 고르기. 어떻게 닫히든 back을 부릅니다 */
let picking = false;
async function pickDir(title, at, set, back) {
  picking = true; P = { items: [], move: false, open: new Map(), to: at && driveOf(at) ? at : home() }; let ok = null;
  ask(title, `<div class="pickl ptree" id="pt" style="max-height:340px"></div><div class="row" id="ptnew"><button class="btn sm" data-a="ptnew">${T('c.newfolder', 0, 'newfolder')}</button></div><p class="help num" id="ptn"></p>`, T('pick.this'), () => { ok = P.to });
  D.addEventListener('close', () => { picking = false; if (ok) set(ok); setTimeout(() => back?.(ok)) }, { once: true }); await pickOpen(P.to); pickTree(); $('#pt .cur')?.scrollIntoView({ block: 'center' });
}
/* 파일 여러 개 고르기: 폴더를 옮겨 다니며 고릅니다 */
let Q = null;
function pickFiles(title, at, kind, set, back) {
  picking = true; Q = { at, on: new Set(), kind }; let ok = false;
  ask(title, `<div class="row"><button class="ib" data-a="qup" title="${t('up')}">${ic('up')}</button><span class="cut grow" id="qat"></span></div><div class="pickl" id="ql" style="height:320px;max-height:320px"></div>`, T('make.add'), () => { ok = true }, 'primary', true);
  D.addEventListener('close', () => { picking = false; if (ok) set([...Q.on]); setTimeout(back) }, { once: true }); qDraw();
}
async function qDraw() {
  let l = [], bad = ''; const at = Q.at; try { l = at ? await invoke('names', { path: at, hidden: cfg('hidden') }) : S.drives.map(d => ({ path: d.path, name: driveName(d), dir: true, kind: 'drive' })) } catch (e) { bad = reason(e) } if (!$('#ql') || at !== Q.at) return; l = l.filter(x => x.dir || !Q.kind || x.kind === Q.kind);
  $('#qat').textContent = at ? where(at) : t('pc'); $('#ql').innerHTML = bad ? `<p class="bad">${esc(bad)}</p>` : l.map(x => x.dir ? `<div class="pi">${Q.kind || !at ? '' : `<input type="checkbox" data-a="qck" data-v="${esc(x.path)}" aria-label="${esc(t('selectit', { n: x.name }))}" ${Q.on.has(x.path) ? 'checked' : ''}>`}<button data-a="qin" data-v="${esc(x.path)}" class="grow row">${ic(x.kind === 'drive' ? 'drive' : 'folder')}<span class="cut grow">${esc(x.name)}</span>${ic('chev')}</button></div>` : `<div class="pi"><label class="grow row"><input type="checkbox" data-a="qck" data-v="${esc(x.path)}" ${Q.on.has(x.path) ? 'checked' : ''}>${ic(FIC[x.kind] || 'file')}<span class="cut grow">${esc(x.name)}</span><small class="mute num">${size(x.size)}</small></label></div>`).join('') || `<div class="empty">${T('empty')}</div>`; qOk();
}
const qOk = () => { const b = D.querySelector('.end [data-a=ok]'); b.disabled = !Q.on.size; b.innerHTML = cntT(Q.on.size, 'make.add') };
Object.assign(A, { qin: p => { Q.at = p; qDraw() }, qup: () => { if (Q.at) { Q.at = isTop(Q.at) ? '' : parent(Q.at) || ''; qDraw() } }, qck: v => { Q.on.has(v) ? Q.on.delete(v) : Q.on.add(v); qOk() } });

/* ---------- 폴더 비교와 백업 ---------- */
const CM = { l: '', r: '', mode: 'backup', f: 'all', skip: new Set(), rows: null, denied: 0, busy: false, err: '', n: 0, run: 0, at: '' }; TS.compare = ['n', true];
const cmNames = { left: 'cmp.left', right: 'cmp.right', diff: 'cmp.diff', same: 'cmp.same', clash: 'cmp.clash' }, cmKey = k => cmNames[k] || 'cmp.all';
/* 할 일: r은 왼쪽에서 오른쪽으로, l은 그 반대, skip은 눌러서 건너뜀, no는 고를 수 없음 */
function cmAct(c) {
  if (c.st === 'same') return ''; if (c.st === 'clash') return 'no'; if (CM.mode === 'backup') { if (c.st === 'right') return 'no' } else if (c.st === 'diff' && Math.abs(c.l.at - c.r.at) <= 2000) return 'no';
  return CM.skip.has(c.rel) ? 'skip' : CM.mode === 'backup' || c.st === 'left' || (c.st === 'diff' && c.l.at > c.r.at) ? 'r' : 'l';
}
const cmTodo = () => (CM.rows || []).filter(c => ['r', 'l'].includes(cmAct(c)));
async function cmRun() {
  if (!CM.l || !CM.r) { CM.rows = null; return S.view === 'compare' && VIEWF.compare(false) } const my = ++CM.run; Object.assign(CM, { busy: true, err: '', n: 0 }); if (S.view === 'compare') VIEWF.compare(false);
  let r = null, err = ''; try { r = await invoke('cmp_go', { left: CM.l, right: CM.r }) } catch (e) { err = String(e) } if (my !== CM.run) return; CM.busy = false; CM.err = err;
  if (r) { const was = CM.skip; CM.rows = r.rows; CM.denied = r.denied.length; CM.skip = new Set(r.rows.filter(c => was.has(c.rel)).map(c => c.rel)) } else { CM.rows = null; if (!err) CM.err = 'stop' } if (S.view === 'compare') VIEWF.compare(false);
}
function onCmp(n) { CM.n = n; const e = $('#cmpn'); if (e) e.textContent = t('cmp.busyn', { n: num(n) }) }
const cmT = k => room(s => s('cmp.' + k), '', ['copy', 'over', 'skip'].map(k => s => s('cmp.' + k)));
VIEWF.compare = (read = true) => {
  if (!CM.at) { const c = cfg('cmp') || {}; CM.at = '1'; CM.l = c.l && driveOf(c.l) ? c.l : ''; CM.r = c.r && driveOf(c.r) ? c.r : ''; CM.mode = c.mode || 'backup' } if (read && !CM.busy) return cmRun() || 0;
  const rows = CM.rows || []; rows.forEach(c => c.a = cmAct(c)); const todo = rows.filter(c => c.a === 'r' || c.a === 'l'), over = todo.filter(c => c.st === 'diff'), n = k => k === 'all' ? rows.length : rows.filter(c => c.st === k).length, show = rows.filter(c => CM.f === 'all' || c.st === CM.f), y = $('#vlist')?.scrollTop || 0;
  const sz = k => c => c[k] ? size(c[k].size) : '', dt = k => c => c[k] ? c[k].when : '', newer = c => c.st !== 'diff' ? '' : Math.abs(c.l.at - c.r.at) <= 2000 ? 0 : c.l.at > c.r.at ? 1 : -1;
  const cols = [{ k: 'n', t: t('col.name'), v: c => c.rel, f: c => { const nm = base(c.rel), dir = c.rel.slice(0, c.rel.length - nm.length).replace(/[\\/]+$/, ''); return `<span class="fn" title="${esc(c.rel)}">${ic(FIC[c.kind] || 'file')}<span class="cut"><b>${esc(nm)}</b>${dir ? ` <span class="mute">${esc(dir)}</span>` : ''}</span>${c.online ? `<span class="od" title="${t('online')}">${ic('cloud')}</span>` : ''}</span>` } },
    { k: 'ls', t: t('cmp.ls'), w: 96, n: 1, v: c => c.l?.size, f: sz('l') }, { k: 'ld', t: t('cmp.ld'), w: 146, v: c => c.l?.at, f: dt('l') },
    { k: 's', t: t('cmp.res'), w: 200, v: c => t(cmNames[c.st]), f: c => c.st === 'same' ? `<span class="mute">${T('cmp.same')}</span>` : `<b style="font-weight:600">${T(cmNames[c.st])}</b>${newer(c) ? `<span class="nw ${newer(c) < 0 && c.a === 'r' ? 'bad' : 'mute'}">${t(newer(c) > 0 ? 'cmp.newl' : 'cmp.newr')}</span>` : ''}` },
    { k: 'a', t: t('cmp.todo'), w: 136, f: c => c.a === '' ? '' : `<button class="todo${['r', 'l'].includes(c.a) ? ' go' : ''}" data-a="cmskip" data-v="${esc(c.rel)}" ${c.a === 'no' ? 'disabled' : ''} title="${t(c.a === 'no' ? c.st === 'clash' ? 'cmp.noclash' : c.st === 'right' ? 'cmp.noright' : 'cmp.nosame' : 'cmp.flip')}">${c.a === 'l' ? ic('left') : ''}${cmT(['skip', 'no'].includes(c.a) ? 'skip' : c.st === 'diff' ? 'over' : 'copy')}${c.a === 'r' ? ic('right') : ''}</button>` },
    { k: 'rs', t: t('cmp.rs'), w: 106, n: 1, v: c => c.r?.size, f: sz('r') }, { k: 'rd', t: t('cmp.rd'), w: 152, v: c => c.r?.at, f: dt('r') }];
  const pick = (k, l) => `<div><span>${T(l)}</span><button class="pick" data-a="cmpick" data-v="${k}" title="${esc(CM[k])}">${ic('folder')}<span class="cut" style="font-size:15px;color:var(--${CM[k] ? 'ink' : 'mute'})">${CM[k] ? esc(where(CM[k])) : t('cmp.pick')}</span></button></div>`;
  const list = CM.busy ? `<div class="empty"><b>${T('cmp.busy')}</b><p class="num" id="cmpn">${T('cmp.busyn', { n: num(CM.n) })}</p><button class="btn" data-a="cmstop">${T('sc.stop')}</button></div>` : CM.err ? `<div class="empty"><b>${T('cmp.e.' + (['samedir', 'nested', 'missing', 'denied', 'stop'].includes(CM.err) ? CM.err : 'other'))}</b><br><button class="btn" data-a="cmrun">${T('cmp.again')}</button></div>` : !CM.rows ? `<div class="empty"><b>${T('cmp.first')}</b>${T('cmp.firstp')}</div>` : show.length ? table('compare', cols, show, c => `data-cmp="${esc(c.rel)}"`) : `<div class="empty"><b>${T(rows.length ? 'cmp.none' : 'cmp.empty')}</b>${rows.length ? t('cmp.nonep') : ''}</div>`;
  $('#main').innerHTML = `<div class="head row"><h1 class="grow">${t('v.compare')}</h1><div class="seg">${['backup', 'both'].map(v => `<button data-a="cmmode" data-v="${v}" aria-pressed="${CM.mode === v}">${T('cmp.' + v)}</button>`).join('')}</div></div><div class="pair">${pick('l', 'cmp.lf')}<button class="ib" style="height:38px" data-a="cmswap" aria-label="${t('cmp.swap')}" title="${t('cmp.swap')}">${ic('swap')}</button>${pick('r', 'cmp.rf')}</div><div class="row" style="padding:0 16px 10px"><div class="chips grow">${['all', 'left', 'right', 'diff', 'same', ...(n('clash') ? ['clash'] : [])].map((k, i, a) => `<button data-a="cmf" data-v="${k}" aria-pressed="${CM.f === k}">${room(s => s(cmKey(k)), '', a.map(x => s => s(cmKey(x))))} <span class="num">${num(n(k))}</span></button>`).join('')}</div><button class="btn sm" data-a="cmrun" ${CM.rows && !CM.busy ? '' : 'disabled'}>${T('cmp.again', 0, 'refresh')}</button></div>${CM.denied && CM.rows ? `<p class="help bad" style="padding:0 16px 8px;margin:0">${T('cmp.denied', { n: num(CM.denied) })}</p>` : ''}<div class="list" id="vlist" tabindex="0" style="border-top:1px solid var(--line)">${list}</div><div class="foot"><span>${CM.busy || !CM.rows ? '' : todo.length ? T('cmp.sum', { a: num(todo.length - over.length), b: num(over.length), s: size(todo.reduce((s, c) => s + (c.a === 'r' ? c.l : c.r).size, 0)) }) : `<span class="mute">${T('cmp.zero')}</span>`}</span><span class="grow mute" style="font-size:13px">${show.length > 3000 ? T('log.more', { n: num(3000) }) : T('cmp.foot')}</span><button class="btn" data-a="cmplan" ${CM.rows && !CM.busy ? '' : 'disabled'}>${T('cmp.plan', 0, 'schedule')}</button><button class="btn primary" data-a="cmgo" ${todo.length && !CM.busy ? '' : 'disabled'}>${T('cmp.go', 0, 'compare')}</button></div>`;
  $('#vlist').scrollTop = y;
};
const cmSave = () => setCfg('cmp', { l: CM.l, r: CM.r, mode: CM.mode });
Object.assign(A, {
  cmplan: () => dlgPlan(null, { act: 'sync', from: CM.l, to: CM.r, both: CM.mode === 'both' }), cmmode: v => { CM.mode = v; CM.skip.clear(); cmSave(); VIEWF.compare(false) }, cmf: v => { CM.f = v; $('#vlist').scrollTop = 0; VIEWF.compare(false) }, cmskip: v => { CM.skip.has(v) ? CM.skip.delete(v) : CM.skip.add(v); VIEWF.compare(false) },
  cmstop: () => invoke('cmp_stop'), cmrun: () => cmRun(), cmswap: () => { [CM.l, CM.r] = [CM.r, CM.l]; CM.skip.clear(); cmSave(); cmRun() },
  cmpick: k => pickDir(t(k === 'l' ? 'cmp.lf' : 'cmp.rf'), CM[k] || CM.l || CM.r || S.path, p => { CM[k] = p; CM.skip.clear(); cmSave(); cmRun() }),
  cmgo: () => {
    const l = cmTodo(), over = l.filter(c => c.st === 'diff'), bad = over.filter(c => c.a === 'r' && c.l.at < c.r.at), on = l.filter(c => c.online).length; if (!l.length) return;
    ask(t('cmp.go'), `<p>${T(CM.mode === 'backup' ? 'cmp.askb' : 'cmp.ask2', { l: `<b>${esc(where(CM.l))}</b>`, r: `<b>${esc(where(CM.r))}</b>` })}</p><p>${T('cmp.sum', { a: num(l.length - over.length), b: num(over.length), s: size(l.reduce((s, c) => s + (c.a === 'r' ? c.l : c.r).size, 0)) })}</p>${bad.length ? `<p class="bad">${T('cmp.askold', { n: num(bad.length) })}</p>` : ''}${on ? `<p class="help">${T('cmp.askon', { n: num(on) })}</p>` : ''}<p class="help">${T('cmp.askh')}</p>`, doT(l.length, 'cmp.do'), () => {
      const items = l.map(c => { const [a, b] = c.a === 'r' ? [CM.l, CM.r] : [CM.r, CM.l]; return { from: joinP(a, c.rel), to: parent(joinP(b, c.rel)), root: b } }); job({ kind: 'sync', items, to: CM.mode === 'backup' ? CM.r : null });
    });
  },
});

/* ---------- 압축과 풀기 ---------- */
const kindOf = p => S.sel.get(p)?.[1] || S.rows.find(r => r.path === p)?.kind;
const dlgZip = need(async l => {
  const info = await invoke('about', { paths: l }), at = S.view === 'files' && !S.q ? S.path : parent(l[0]), x = info[0], sum = info.some(i => i.size == null) ? '' : ', ' + size(info.reduce((s, i) => s + i.size, 0));
  form(t('c.zip.s'), { name: l.length === 1 ? x.dir ? x.name : splitExt(x.name)[0] : isTop(at) ? t('zip.name') : base(at), ext: 'zip', to: at }, s => {
    const n = s.name.trim(), ok = goodName(n); return { ok: doT(l.length, 'c.zip.s'), off: !ok, form: `<div class="row fld"><label style="flex:1.6">${t('zip.file')}${fTxt('name', s.name)}</label><label>${T('zip.fmt')}${fSel('ext', [['zip', t('zip.rec')], ['7z', '7z'], ['tar', 'TAR']], s.ext)}</label></div>${fDir('to', s.to, 'to.save')}`,
      out: (ok || !n ? '' : `<p class="help bad">${T('w.badname')}</p>`) + rowsBox(t('zip.list', { n: num(l.length) }) + sum, info.map(i => [ic(FIC[i.kind] || 'file'), esc(i.name), i.size == null ? '' : size(i.size)]), `<p class="help">${room(w => (ok ? w('zip.out', { n: esc(`${n}.${s.ext}`) }) + ' ' : '') + w('zip.keep'))}</p>`) };
  }, s => { job({ kind: 'zip', items: l.map(it1), to: s.to, name: `${s.name.trim()}.${s.ext}` }) });
});
const isArc = p => /\.(zip|7z|tar|tgz|tar\.gz)$/i.test(p);
async function dlgUnzip() {
  const p = targets().find(isArc); if (!p) return toast(t(targets().length ? 'unzip.fmt' : 'unzip.first')); let l; try { l = await invoke('zip_list', { path: p }) } catch (e) { return toast(reason(e)) } if (!l.n) return toast(t('unzip.none'));
  form(t('c.unzip.s'), { to: parent(p), sub: true, name: splitExt(base(p))[0].replace(/[. ]+$/, ''), open: true }, s => { const n = s.name.trim(), ok = !s.sub || goodName(n); return { ok: doT(l.n, 'unzip.do'), off: !ok, form: `<p class="mute cut">${esc(base(p))}, ${t('unzip.size', { s: size(l.size) })}</p>${fDir('to', s.to, 'unzip.to')}<div class="row" style="margin-bottom:12px;min-height:38px">${fCk('sub', s.sub, T('unzip.sub'))}${s.sub ? fTxt('name', s.name, `aria-label="${t('unzip.subn')}" style="flex:1"`) : ''}</div>${fCk('open', s.open, T('unzip.open'))}`,
    out: (ok || !n ? '' : `<p class="help bad">${T('w.badname')}</p>`) + '<div style="height:14px"></div>' + rowsBox(t('unzip.list', { n: num(l.n) }), l.rows.map(x => [ic(FIC[x.kind] || 'file'), esc(x.name), size(x.size)]), l.n > l.rows.length && l.rows.length <= 200 ? `<p class="help">${T('log.more', { n: num(l.rows.length) })}</p>` : '') } },
    async s => { const r = await job({ kind: 'unzip', items: [it1(p)], to: s.to, name: s.sub ? s.name.trim() : '' }); if (!s.open || !r || !r.can || r.state === 'cancel') return; const d = s.sub && (await invoke('log_steps', { id: r.id })).steps.find(x => x.do === 'dir'); openDir(d ? d.path : s.to) });
}

/* ---------- PDF ---------- */
const isPdf = p => /\.pdf$/i.test(p), pdfInfo = async l => (await invoke('pdf_info', { paths: l })).map((x, i) => ({ path: l[i], ...x })), pdfAt = l => l.length ? parent(l[0]) : S.view === 'files' ? S.path : home();
const mvBtns = (i, n, name) => [['up', 'rib.up', i > 0], ['down', 'rib.down', i < n - 1], ['rm', 'pdf.rm', true]].map(([a, k, on]) => `<button class="ib" data-a="fact" data-v="${a}|${i}" aria-label="${esc(name)} ${t(k)}" title="${t(k)}" ${on ? '' : 'disabled'}>${a === 'down' ? ic('up').replace('<svg', '<svg style="transform:rotate(180deg)"') : ic(a === 'rm' ? 'x' : 'up')}</button>`).join('');
async function dlgPdfMerge() {
  const l0 = targets().filter(isPdf), swap = (a, i, d) => { [a[i], a[i + d]] = [a[i + d], a[i]] };
  form(t('c.pdfmerge.s'), { l: await pdfInfo(l0), name: t('pdf.name'), to: pdfAt(l0) }, s => {
    const l = s.l, n = s.name.trim().replace(/\.pdf$/i, ''), bad = l.some(x => x.err), ok = goodName(n); return { ok: l.length > 1 ? doT(l.length, 'pdf.do') : T('pdf.do'), off: l.length < 2 || !ok || bad,
      form: `<h2>${T('pdf.order')}</h2><div class="plist steps" style="max-height:250px">${l.map((f, i) => `<div><span class="num mute" style="width:18px">${i + 1}</span>${ic('pdf')}<span class="cut grow" title="${esc(f.path)}">${esc(base(f.path))}</span><span class="${f.err ? 'bad' : 'mute'} num">${f.err ? esc(reason(f.err)) : t('pdf.pages', { n: num(f.n) })}</span>${mvBtns(i, l.length, base(f.path))}</div>`).join('') || `<div class="mute">${T('pdf.none')}</div>`}</div><button class="btn sm" data-a="pdfadd" style="margin-bottom:12px">${T('pdf.add', 0, 'plus')}</button><div class="fld"><label>${T('zip.file')}${fTxt('name', s.name)}</label></div>${fDir('to', s.to, 'to.save')}`,
      out: !ok && n ? `<p class="help bad">${T('w.badname')}</p>` : l.length > 1 && !bad ? `<p class="help">${T('pdf.out', { p: num(l.reduce((a, x) => a + x.n, 0)), n: esc(n + '.pdf') })}</p>` : '' };
  }, s => { job({ kind: 'merge', items: s.l.map(x => it1(x.path)), to: s.to, name: s.name.trim().replace(/\.pdf$/i, '') + '.pdf' }) }, { up: (s, i) => swap(s.l, +i, -1), down: (s, i) => swap(s.l, +i, 1), rm: (s, i) => s.l.splice(i, 1) });
}
A.pdfadd = () => { const f = FM; pickFiles(t('pdf.add'), f.s.to, 'pdf', async l => { f.more = pdfInfo(l) }, async () => { if (f.more) { f.s.l.push(...await f.more); f.more = null } FM = f; formDraw(true) }) };
function ranges(v, max) { const out = []; for (const x of v.split(',').map(x => x.trim()).filter(Boolean)) { const m = x.match(/^(\d+)(?:\s*[-~]\s*(\d+))?$/); if (!m) return []; const a = +m[1], b = +(m[2] || m[1]); if (a < 1 || b < a || b > max) return []; out.push([a, b]) } return out }
async function dlgPdfSplit() {
  const p = targets().find(isPdf); if (!p) return toast(t('pdf.first')); const [f] = await pdfInfo([p]); if (f.err) return toast(reason(f.err)); if (f.n < 2) return toast(t('pdf.one'));
  const b = splitExt(base(p))[0], name = ([a, z]) => t('pdf.part', { b, p: a === z ? a : `${a}-${z}` }) + '.pdf';
  form(t('c.pdfsplit.s'), { how: 'each', n: '2', r: '1-2', to: parent(p) }, s => {
    const w = s.how === 'each' ? 1 : Math.max(1, Math.floor(+s.n) || 1); s.g = s.how === 'range' ? ranges(s.r, f.n) : Array.from({ length: Math.ceil(f.n / w) }, (_, i) => [i * w + 1, Math.min(f.n, i * w + w)]);
    return { ok: s.g.length ? T('pdf.into', { n: num(s.g.length) }) : T('c.pdfsplit.s'), off: !s.g.length, form: `<p class="mute cut">${esc(base(p))}, ${t('pdf.pages', { n: num(f.n) })}</p><div class="fld">${t('pdf.how')}${fSeg('how', ['each', 'every', 'range'].map(k => [k, T('pdf.' + k)]), s.how)}</div>${s.how === 'every' ? `<label class="fld">${T('pdf.per')}${fTxt('n', s.n, `type="number" min="1" max="${f.n}"`)}</label>` : s.how === 'range' ? `<label class="fld">${T('pdf.ranges')}${fTxt('r', s.r)}</label>` : ''}${fDir('to', s.to, 'to.save')}`,
      out: s.g.length ? rowsBox(t('pdf.made', { n: num(s.g.length) }), s.g.map(x => [ic('pdf'), esc(name(x)), t('pdf.pages', { n: num(x[1] - x[0] + 1) })]), `<p class="help">${T('zip.keep')}</p>`) : `<p class="help bad">${T('pdf.bad', { n: num(f.n) })}</p>` };
  }, s => { job({ kind: 'split', items: [it1(p)], to: s.to, name: '', parts: s.g.map(x => [...x, name(x)]) }) });
}

/* ---------- 형식 변환 ---------- */
const CONV = { image: ['jpg', 'png', 'webp', 'bmp', 'gif'], music: ['mp3', 'm4a', 'flac', 'wav'], video: ['mp4', 'mkv', 'webm', 'gif'] }, FMT = { webp: 'WebP', webm: 'WebM' }, fmtName = f => FMT[f] || f.toUpperCase();
const extOf = p => splitExt(base(p))[1].slice(1).toLowerCase().replace('jpeg', 'jpg');
async function dlgConvert(s0) {
  const all = targets().map(p => ({ path: p, kind: kindOf(p) })).filter(f => CONV[f.kind]), kinds = Object.keys(CONV).filter(k => all.some(f => f.kind === k)); if (!kinds.length) return toast(t('conv.first')); const tool = await invoke('tool_state');
  const done = (s, f) => extOf(f.path) === s.fmt && !+s.px && s.q === 'high', list = s => all.filter(f => f.kind === s.type);
  form(t('c.convert.s'), s0 || { type: kinds[0], fmt: CONV[kinds[0]][0], audio: false, q: 'high', px: '0', to: '', old: 'keep' }, s => {
    const only = s.type === 'video' && s.audio, F = only ? CONV.music : CONV[s.type]; if (!F.includes(s.fmt)) s.fmt = F[0]; const mov = s.type === 'video' && s.fmt === 'gif', px = s.type === 'image' ? [['0', t('conv.px0')], ...['3840', '1920', '1280'].map(n => [n, t('conv.px', { n })])] : mov ? ['480', '640', '320'].map(n => [n, t('conv.px', { n })]) : [['0', t('conv.px0')], ['1920', '1080p'], ['1280', '720p']]; if (!px.some(x => x[0] === s.px)) s.px = px[0][0];
    const l = list(s), go = l.filter(f => !done(s, f)), lossy = ['jpg', 'webp', 'mp3', 'm4a', 'mp4', 'mkv', 'webm'].includes(s.fmt) || mov, lk = s.old === 'trash' && go.some(f => byProt(f.path)), still = s.type === 'image' && l.some(f => ['gif', 'webp'].includes(extOf(f.path))); if (!lossy) s.q = 'high'; s.go = go;
    return { ok: doT(go.length, 'conv.do'), off: !go.length || lk, form: `${kinds.length > 1 ? `<div class="fld">${t('conv.type')}${fSeg('type', kinds.map(k => [k, `${T('conv.' + k)} ${num(all.filter(f => f.kind === k).length)}`]), s.type)}</div>` : ''}${s.type === 'video' ? `<div style="margin-bottom:12px">${fCk('audio', s.audio, T('conv.audio'))}</div>` : ''}<div class="fld">${t('conv.to')}${fSeg('fmt', F.map(x => [x, fmtName(x)]), s.fmt)}</div><div class="row fld"><label>${T('conv.q')}${fSel('q', ['high', 'mid', 'low'].map(k => [k, t('conv.' + k)]), s.q, lossy ? '' : `disabled title="${t('conv.qoff')}"`)}</label>${s.type === 'music' || only ? '' : `<label>${T('conv.size')}${fSel('px', px, s.px)}</label>`}</div><div class="row fld"><label>${T('to.save')}${fSel('where', [['', t('conv.here')], ['pick', s.to ? where(s.to) : t('conv.other')]], s.to ? 'pick' : '')}</label><label>${T('conv.old')}${fSel('old', [['keep', t('conv.keep')], ['trash', t('conv.trash')]], s.old)}</label></div>`,
      out: rowsBox(t('conv.res'), l.map(f => [ic(FIC[f.kind]), esc(base(f.path)), done(s, f) ? t('conv.same') : esc(splitExt(base(f.path))[0] + '.' + s.fmt)])) + (lk ? `<p class="help bad">${T('conv.prot')}</p>` : '') + (still && !['gif'].includes(s.fmt) ? `<p class="help">${T('conv.still')}</p>` : '') + (s.type !== 'image' && !tool.ready ? `<p class="help">${T('conv.need', { s: size(tool.size) })}</p>` : '') };
  }, async s => { const send = () => { if (s.old === 'trash') s.go.forEach(f => S.sel.delete(f.path)); job({ kind: 'convert', items: s.go.map(f => it1(f.path)), to: s.to || null, name: '', conv: { fmt: s.fmt, q: s.q, px: +s.px, audio: s.type === 'video' && s.audio, trash: s.old === 'trash' } }) }; if (s.type === 'image' || tool.ready) return send(); setTimeout(() => dlgTool(tool, send)) });
}
function pickWhere(v) { const f = FM; if (v) pickDir(t('to.save'), f.s.to || S.path, p => { f.s.to = p }, () => { FM = f; formDraw(true) }); else { f.s.to = ''; formDraw() } }
/* FFmpeg는 음악이나 동영상을 처음 변환할 때 한 번만, 물어보고 내려받습니다 */
let toolN = 0;
function dlgTool(st, then) {
  ask(t('tool.t'), `<p>${T('tool.p', { s: size(st.size) })}</p><div class="sumy"><b>${T('tool.w')}</b><span>${T('tool.wp')}</span></div><div class="sumy"><b>${T('tool.y')}</b><span>${T('tool.yp')}</span></div><p class="help" style="margin-top:10px">${T('tool.h')}</p><div id="toolb"></div>`, t('tool.ok'), () => {
    const b = D.querySelector('.end [data-a=ok]'); b.disabled = true; $('#toolb').innerHTML = `<div class="pb"><i style="width:0%"></i></div><p class="help num" id="tooln">${T('tool.run')}</p>`; toolN = st.size;
    invoke('tool_get').then(() => { if ($('#toolb')) D.close(); then() }, e => { const w = String(e); if (w === 'stop' || !$('#toolb')) return w === 'stop' || toast(t('tool.bad')); $('#toolb').innerHTML = `<p class="bad">${T(w === 'full' ? 'w.full' : w === 'sha' ? 'tool.sha' : w === 'nolog' ? 'net.nolog' : 'tool.bad')}</p>`; b.disabled = false }); return false;
  }); D.addEventListener('close', () => { if (toolN) invoke('tool_stop'); toolN = 0 }, { once: true });
}
function onTool(n) { const b = $('#toolb .pb i'); if (b) { b.style.width = Math.min(100, n / toolN * 100) + '%'; $('#tooln').textContent = `${size(n)} / ${size(toolN)}` } }
