'use strict';
/* 폴더 화면과 같은 목록을 쓰는 화면: 즐겨찾기, 태그, 모아보기, 저장소 분석. 그리고 태그 편집과 일괄 이름 바꾸기 */

const LV = { favs: { sort: ['name', true], kind: '' }, tags: { sort: ['name', true], on: [], all: true, q: '', open: false }, multi: { sort: ['name', true], at: new Map(), deep: true, q: '', kind: '', kinds: [], open: new Map() }, usage: { sort: ['size', false], tab: 'dir', dir: '', at: '', back: false } };
const src = () => { const v = LV[S.view]; switch (S.view) { case 'favs': return v.kind === 'grp' ? { of: 'favs', kind: '', grp: true, shut: cfg('favshut') } : { of: 'favs', kind: v.kind }; case 'tags': return { of: 'tags', tags: v.on, all: v.all }; case 'multi': { const p = [...v.at.values()].filter(driveOf); return p.length ? { of: 'multi', paths: p, deep: v.deep } : null } case 'usage': return v.tab === 'cond' ? cSrc() : v.tab === 'big' ? { of: 'big', path: S.drives.find(d => d.id === v.at)?.path || null } : v.dir ? { of: 'under', path: v.dir } : null } return null };
/* 줄을 보이는 만큼만 그리는 목록이 있는 화면인지 */
const isList = () => S.view === 'files' || (S.view in LV && !(S.view === 'usage' && !src()));
const sortNow = () => S.view === 'files' ? S.sort : LV[S.view]?.sort || S.sort;
const query = () => S.view === 'files' ? S.q : S.view === 'multi' ? LV.multi.q.trim() : '';

/* ---------- 즐겨찾기와 태그의 상태 ---------- */
function setMarks(m) { S.marks = m; S.favset = new Set(m.favs.map(low)); S.grpmap = new Map(m.groups.flatMap(g => g.items.map(p => [low(p), g.name]))); S.tagmap = new Map(m.tags.map(([p, l]) => [low(p), l])); LV.tags.on = LV.tags.on.filter(x => m.names.includes(x)) }
setMarks({ favs: [], groups: [], names: [], tags: [] });
const tagsOf = p => S.tagmap.get(low(p)) || [], isFav = p => S.favset.has(low(p)), allFav = l => l.length > 0 && l.every(isFav);
const marked = async (cmd, a) => { try { setMarks(await invoke(cmd, a)); drawMarks(); return true } catch (e) { toast(reason(e)); return false } };
function drawMarks() { if (['favs', 'tags'].includes(S.view)) load(true); else if (isList()) paint(); drawSide() }
async function setFav(l, on) { const groups = structuredClone(S.marks.groups); if (await marked('fav_set', { paths: l, on })) toast(t(on ? 'fav.added' : 'fav.removed', { n: num(l.length) }), t(on ? 'fav.show' : 'c.undo'), on ? () => go('favs') : async () => await marked('fav_set', { paths: l, on: true }) && grpSave(groups)) }
/* 그룹이 있으면 추가할 그룹을 하위 메뉴에서 선택합니다. */
const favItem = (l = targets()) => ({ ...item('fav'), w: allFav(l) ? 'fav.del' : 'c.fav', ...(l.length && !allFav(l) && S.marks.groups.length ? { sub: grpSub(l) } : {}), run: () => l.length ? setFav(l, !allFav(l)) : toast(t('pickfirst')) });
const setTag = (l, x, on) => marked('tag_set', { paths: l, on: on ? [x] : [], off: on ? [] : [x], names: null });
const byName = (a, b) => a.localeCompare(b, document.documentElement.lang);
const tagMenu = l => [...[...S.marks.names].sort(byName).slice(0, 15).map(x => { const on = l.length > 0 && l.every(p => tagsOf(p).includes(x)); return { label: x, check: on, run: () => l.length ? setTag(l, x, !on) : toast(t('pickfirst')) } }), ...(S.marks.names.length ? ['-'] : []), { w: 'tag.edit', icon: 'plus', run: () => l.length ? dlgTags(l) : toast(t('pickfirst')) }];
const tagItem = (l = targets()) => ({ w: 'c.tag.s', icon: 'tag', sub: tagMenu(l) });
const chips = p => { const l = tagsOf(p); return l.length && !colsNow().includes('tags') ? `<span class="chip tg" title="${esc(l.join(', '))}"><span class="cut">${esc(l[0])}</span>${l.length > 1 ? ` +${l.length - 1}` : ''}</span>` : '' };
const tagCell = p => tagsOf(p).map(x => `<button class="chip${S.view === 'tags' && LV.tags.on.includes(x) ? ' on' : ''}" data-a="${S.view === 'tags' ? 'tagpick' : 'tagfind'}" data-v="${esc(x)}">${esc(x)}</button>`).join(' ');
const tagRow = p => `<div class="row" style="flex-wrap:wrap;gap:6px;margin-top:12px">${tagsOf(p).map(x => `<button class="chip" data-a="tagfind" data-v="${esc(x)}" title="${t('tag.find')}">${esc(x)}</button>`).join('')}<button class="btn sm" style="min-height:26px;padding:0 9px" data-a="tagmenu" data-v="${esc(p)}">${T('c.tag.s', 0, 'tag')}</button></div>`;

/* 태그 편집 창 */
let TG = null;
function dlgTags(l) {
  const has = x => { const n = l.filter(p => tagsOf(p).includes(x)).length; return n === l.length ? 1 : n ? 2 : 0 }; TG = { l, tags: [...S.marks.names].sort(byName).map(x => ({ t: x, on: has(x) })), gone: [] };
  ask(t('tag.edit').replace(/\.{3}$/, ''), `<p class="mute">${esc(nameList(l))}</p><label class="fld" for="tagin">${T('tag.new')}</label><div class="row"><input class="inp grow" id="tagin" maxlength="20" placeholder="${esc(t('tag.newp'))}" autocomplete="off"><button class="btn" data-a="tagadd">${T('make.add')}</button></div><h2 style="margin-top:18px">${T('tag.on')}</h2><div id="taglist"></div>`, T('save'), () => {
    addTag(); marked('tag_set', { paths: l, on: TG.tags.filter(x => x.on === 1).map(x => x.t), off: TG.tags.filter(x => !x.on).map(x => x.t), names: TG.tags.map(x => x.t) }).then(ok => ok && toast(t('tag.saved')));
  }); drawTags(); $('#tagin').focus();
}
function drawTags() {
  const gone = TG.gone.filter(x => S.marks.tags.some(m => m[1].includes(x)));
  $('#taglist').innerHTML = (TG.tags.length ? `<div class="tagl">${TG.tags.map((x, i) => `<span class="tagc" data-on="${x.on}"><button data-a="tagon" data-v="${i}" aria-pressed="${x.on === 2 ? 'mixed' : !!x.on}">${x.on === 1 ? ic('check') : ''}${esc(x.t)}${x.on === 2 ? ` <small>${t('tag.some')}</small>` : ''}</button><button data-a="tagdel" data-v="${i}" aria-label="${esc(t('tag.del', { n: x.t }))}" title="${esc(t('tag.del', { n: x.t }))}">${ic('x')}</button></span>`).join('')}</div>` : `<p class="mute">${T('tag.none')}</p>`) + (gone.length ? `<p class="mute" style="font-size:13px">${esc(t('tag.gone', { n: gone.join(', ') }))}</p>` : '');
}
function addTag() {
  const i = $('#tagin'), v = i.value.trim().replace(/^#+/, '').replace(/\s+/g, ' ').trim(); i.value = ''; if (!v) return;
  const o = TG.tags.find(x => low(x.t) === low(v)); if (o) o.on = 1; else { TG.tags.push({ t: v, on: 1 }); TG.gone = TG.gone.filter(x => x !== v) } drawTags();
}
D.addEventListener('keydown', e => { if (e.target.id === 'tagin' && e.key === 'Enter' && !e.isComposing) { e.preventDefault(); addTag() } });

/* ---------- 화면 윗부분 ---------- */
const vhead = v => `<div class="head"><h1>${t('v.' + v)}</h1></div>`;
/* 탭의 폭은 모두 같습니다. 항목은 [값, 말, 고름, 이름 뒤의 개수] */
const vtabs = (a, l, end = '') => { const f = ([, k, , n]) => s => s(k) + (n ?? ''); return `<div class="tabs" role="tablist">${l.map(x => `<button role="tab" data-a="${a}" data-v="${x[0]}" aria-selected="${!!x[2]}">${room(f(x), '', l.map(f))}</button>`).join('')}${end}</div>` };
const LHEAD = {
  favs: list => `<div class="head row"><h1 class="grow">${t('v.favs')}</h1><button class="btn sm" data-a="fgnew" ${byGrp() ? '' : 'style="visibility:hidden"'}>${T('fg.new', 0, 'plus')}</button></div>` + vtabs('favtab', [['', 'cmp.all'], ['grp', 'fg.by'], ['file', 'fg.byfile'], ['dir', 'fg.bydir']].map(x => [...x, LV.favs.kind === x[0]])) + list,
  tags: list => { const v = LV.tags; return vhead('tags') + `<div class="bar" style="flex-wrap:wrap"><div class="tdd" id="tdd"></div>${v.on.map(x => `<span class="tagc" data-on="1"><button data-a="tagpick" data-v="${esc(x)}" title="${t('tag.unpick')}">${esc(x)}${ic('x')}</button></span>`).join('')}${v.on.length > 1 ? `<select class="inp" id="tall" style="height:34px" aria-label="${t('tag.many')}"><option value="1" ${v.all ? 'selected' : ''}>${t('tag.all')}</option><option value="" ${v.all ? '' : 'selected'}>${t('tag.any')}</option></select>` : ''}${v.on.length ? `<button class="btn sm quiet" data-a="tagclear">${T('clearall')}</button>` : ''}<span class="grow"></span><span class="mute num">${T('prot.n', { d: num(S.dirs), f: num(S.files) })}</span></div>` + list },
  multi: list => { const v = LV.multi, k = v.kinds.includes(v.kind) || !v.kind ? v.kinds : [...v.kinds, v.kind]; return `<div class="bar"><div class="find">${ic('search')}<input class="inp" id="mq" type="search" placeholder="${esc(t('multi.q'))}" value="${esc(v.q)}"></div><select class="inp" id="mk" style="height:34px" aria-label="${t('col.type')}"><option value="">${t('multi.kinds')}</option>${k.map(x => `<option value="${x}" ${v.kind === x ? 'selected' : ''}>${t('kind.' + x)}</option>`).join('')}</select><span class="grow"></span><span class="mute num">${t('count', { n: num(S.files) })}, ${size(S.size)}</span></div>${list}` },
  usage: list => { const v = LV.usage; return usageHead() + (v.tab === 'dir' ? `<div class="bar"><button class="ib" data-a="udir" data-v="" title="${t('usage.back')}">${ic('back')}</button><b class="cut" style="font-weight:650">${esc(where(v.dir))}</b><span class="mute num">${T('usage.n', { n: num(S.files), s: size(S.size) })}</span><span class="grow"></span><button class="btn sm" data-a="dir" data-v="${esc(v.dir)}">${T('usage.open', 0, 'folder')}</button></div>` : usageBar()) + list },
};
const usageTabs = end => vtabs('utab', ['dir', 'big', 'cond'].map(k => [k, 'usage.' + k, LV.usage.tab === k]), end);
/* 목록이 비었을 때 */
const LNONE = { favs: () => ['favs.none' + { grp: 'a', '': 'a', file: '', dir: 'd' }[LV.favs.kind], 'favs.nonep'], tags: () => LV.tags.on.length ? ['tags.nohit', LV.tags.on.length > 1 && LV.tags.all ? 'tags.nohitp' : 'tags.nonep'] : ['tags.none', 'tags.nonep'], multi: () => !LV.multi.at.size ? ['multi.none', 'multi.nonep'] : LV.multi.q.trim() || LV.multi.kind ? ['empty.q', 'multi.nohitp'] : ['multi.empty', 'multi.emptyp'], usage: () => LV.usage.tab === 'cond' ? ['cd.none', 'cd.nonep'] : ['multi.empty', 'usage.emptyp'] };
/* 목록을 다시 그린 뒤 할 일 */
function lafter() { if (S.view === 'tags') drawTdd(); if (S.view === 'multi') drawPick(); if (S.view === 'usage') cExts() }

/* 태그 고르기 */
function drawTdd() {
  const el = $('#tdd'), v = LV.tags; if (!el) return; const n = {}; for (const [, l] of S.marks.tags) for (const x of l) n[x] = (n[x] || 0) + 1; const q = low(v.q.trim().replace(/^#+/, '')), l = S.marks.names.filter(x => low(x).includes(q)).sort(byName);
  if (!$('#tq')) el.innerHTML = `${ic('tag')}<input class="inp" id="tq" role="combobox" aria-controls="tddl" aria-label="${t('tag.pick')}" placeholder="${esc(t('tag.pick'))}" autocomplete="off" value="${esc(v.q)}"><button class="ib" data-a="tddtoggle" tabindex="-1" aria-label="${t('tag.pick')}">${ic('chev')}</button><div id="tddl" class="tddl"></div>`;
  $('#tq').setAttribute('aria-expanded', v.open); const p = $('#tddl'); p.hidden = !v.open;
  p.innerHTML = l.map(x => `<button data-a="tagpick" data-v="${esc(x)}" aria-pressed="${v.on.includes(x)}">${v.on.includes(x) ? ic('check') : '<i></i>'}<span class="cut">${esc(x)}</span><span class="mute num">${T('count', { n: num(n[x] || 0) })}</span></button>`).join('') || `<p class="mute">${T(S.marks.names.length ? 'tag.nomatch' : 'tag.noyet')}</p>`;
}
const tddShow = on => { const v = LV.tags; v.open = on; if (!on) { v.q = ''; if ($('#tq')) $('#tq').value = '' } drawTdd() };
addEventListener('pointerdown', e => { if (LV.tags.open && !e.target.closest('#tdd')) tddShow(false) }, true);
addEventListener('click', e => { if (e.target.id === 'tq' && !LV.tags.open) tddShow(true) });
let mT = 0;
addEventListener('input', e => { if (e.target.id === 'tq') { LV.tags.q = e.target.value; LV.tags.open = true; drawTdd() } if (e.target.id === 'mq') { clearTimeout(mT); mT = setTimeout(() => { if ($('#mq') && $('#mq').value !== LV.multi.q) { LV.multi.q = $('#mq').value; load() } }, 180) } });
addEventListener('change', e => { if (e.target.id === 'mk') { LV.multi.kind = e.target.value; load() } if (e.target.id === 'tall') { LV.tags.all = !!e.target.value; load() } });
addEventListener('keydown', e => {
  const u = e.key === 'Enter' && e.target.closest?.('[data-udir]'); if (u) { e.preventDefault(); return A.udir(u.dataset.udir) } const ur = e.key.startsWith('Arrow') && e.target.closest?.('tr[data-udir]'), un = ur && { ArrowDown: ur.nextElementSibling, ArrowUp: ur.previousElementSibling }[e.key]; if (un) { e.preventDefault(); un.focus(); return uPick(un) }
  const el = e.target.closest?.('#tdd'); if (!el || e.isComposing) return; const v = LV.tags, bs = [...$$('#tddl button')], i = bs.indexOf(document.activeElement);
  if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); $('#tq').focus(); tddShow(false) } else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); e.stopPropagation(); if (!v.open) tddShow(true); else if (e.key === 'ArrowUp' && i <= 0) $('#tq').focus(); else bs[Math.min(bs.length - 1, i + (e.key === 'ArrowDown' ? 1 : -1))]?.focus() }
  else if (e.key === 'Enter' && e.target.id === 'tq') { e.preventDefault(); if (v.open && bs.length) bs[0].click(); else tddShow(true) }
}, true);

/* 폴더 고르기. 모아보기와 중복 파일의 범위가 함께 씁니다. v에는 고른 폴더(at), 펼친 폴더(open), 스크롤 자리(y)가 있습니다. */
function chkTree(el, v, tw, pick) {
  if (!el) return; const y = v.y || 0;
  const row = (p, k, name, hid, by) => { const on = v.at.has(k); return { cls: on ? ' cur' : '', on: v.deep && (by || on), html: `<label class="nm" ${by && !on ? `title="${t('multi.by')}"` : ''}><input type="checkbox" data-a="${pick}" data-v="${esc(p)}" ${on || by ? 'checked' : ''} ${by && !on ? 'disabled' : ''}>${name}</label>` } };
  el.innerHTML = dirTree(v.open, tw, row); el.scrollTop = y; el.onscroll = () => v.y = el.scrollTop;
}
async function chkTwist(v, p) { const k = low(p); if (v.open.has(k)) v.open.delete(k); else { v.open.set(k, p); if (!S.kids[k]) await readKids(p) } }
function drawPick() {
  const v = LV.multi; $('#tree').innerHTML = `<div class="mh"><b>${T('multi.pick')}</b><span class="mute num">${T('count', { n: num(v.at.size) })}</span><span class="grow"></span><button class="btn sm quiet" data-a="mclear" ${v.at.size ? '' : 'disabled'}>${T('clearall')}</button></div><div class="tl" id="mpick"></div><label class="ck"><input type="checkbox" data-a="mdeep" ${v.deep ? 'checked' : ''}>${T('multi.deep')}</label>`; chkTree($('#mpick'), v, 'mtw', 'mdir');
}
function pickMulti(p, on) { const v = LV.multi, k = low(p); on ?? !v.at.has(k) ? v.at.set(k, p) : v.at.delete(k); setCfg('multi', [...v.at.values()]) }
const multiItem = p => { const on = LV.multi.at.has(low(p)); return { w: on ? 'multi.del' : 'multi.add', icon: 'folders', run: () => { pickMulti(p, !on); S.view === 'multi' ? load() : toast(t(on ? 'multi.deled' : 'multi.added', { n: nameOf(p), k: num(LV.multi.at.size) }), t('multi.show'), () => go('multi')) } } };

/* 저장소 분석의 첫 화면 */
const ubar = (v, m) => `<span class="row"><span class="num" style="width:62px;flex:none">${size(v)}</span><span class="pb grow"><i style="width:${m ? v / m * 100 : 0}%"></i></span></span>`;
TS.usage = ['size', false];
VIEWF.usage = async (read = true) => {
  let err = false; if (read || !S.udirs) { try { S.udirs = await invoke('usage_dirs') } catch { err = true; S.udirs = null } if (S.view !== 'usage' || src()) return } const l = uDirs(), m = Math.max(0, ...l.map(x => x.size));
  page('usage', usageBar(), err ? `<div class="empty"><b>${T('usage.need')}</b><br><button class="btn primary" data-a="cmd" data-v="firstscan">${T('search.go')}</button></div>` : table('usage', [{ k: 'name', t: t('col.name'), v: x => nameOf(x.path), f: x => `<span class="fn">${ic(iconOf(x.path))}<b class="cut">${esc(nameOf(x.path))}</b></span>` }, { k: 'path', t: t('col.path'), w: 220, v: x => where(parent(x.path) || ''), f: x => esc(crumbs(x.path).slice(0, -1).map(c => c[0]).join(' › ')) }, { k: 'files', t: t('usage.files'), w: 100, n: 1, f: x => num(x.files) }, { k: 'size', t: t('col.size'), w: 300, f: x => ubar(x.size, m) }], l, x => `data-udir="${esc(x.path)}" tabindex="0" aria-selected="${x.path === S.upick}" title="${t('usage.dbl')}"`)); drawSide();
};
const uPick = r => { S.upick = r.dataset.udir; for (const x of $$('tr[data-udir]')) x.setAttribute('aria-selected', x === r); drawSide() };
document.addEventListener('click', e => { const r = e.target.closest('tr[data-udir]'); if (r) uPick(r) });
document.addEventListener('dblclick', e => { const r = e.target.closest('[data-udir]'); if (r) A.udir(r.dataset.udir) });

/* ---------- 일괄 이름 바꾸기 ---------- */
const RD = { find: '', rep: '', cut: '', cn: 4, ca: 1, cb: 4, order: ['date', 'text', 'num', 'keep'], dateOn: true, date: 'shot', fmt: 'YYYY-MM-DD', textOn: false, text: '', num: true, from: 1, dig: 3, keep: false, sep: '_', ext: 'lower', clash: 'num' };
const PART = { date: ['dateOn', 'ren.date'], text: ['textOn', 'ren.text'], num: ['num', 'ren.num'], keep: ['keep', 'ren.keep'] };
let R = null, rP = [], rN = 0, rT = 0;
const ropt = (k, a) => a.map(([v, l]) => `<option value="${v}" ${R[k] === v ? 'selected' : ''}>${l}</option>`).join('');
const rnum = (k, label, max = 99) => `<input class="inp" type="number" min="${k === 'from' ? 0 : 1}" max="${max}" data-r="${k}" value="${R[k]}" aria-label="${esc(label)}">`;
/* 번호를 화면에 보이는 순서대로 붙이려고 목록의 순서로 받습니다 */
async function ordered(l) { const k = isList() ? await invoke('keys', { seq: S.seq, from: 0, to: MAX }) || [] : [], want = new Set(l), o = k.map(x => x[1]).filter(p => want.delete(p)); return [...o, ...want] }
async function dlgRename() {
  let l = targets(); if (!l.length && S.view === 'files') l = (await invoke('keys', { seq: S.seq, from: 0, to: MAX }) || []).filter(k => k[3] !== 'folder').map(k => k[1]); if (!l.length) return toast(t(S.view === 'files' ? 'ren.nofile' : 'pickfirst')); if (await guarded(l)) return;
  rP = await ordered(l); R = { ...RD, ...cfg('ren'), find: '', rep: '', cut: '' };
  dlg(t('c.rename').replace(/\.{3}$/, ''), `<div class="split ren"><div><h2>${T('ren.words')}</h2><div class="row fld"><label>${T('ren.find')}<input class="inp" data-r="find" value=""></label><label>${T('ren.rep')}<input class="inp" data-r="rep" value="" placeholder="${esc(t('ren.repp'))}"></label></div><h2>${T('ren.cut')}</h2><div id="cutbox"></div><h2>${T('ren.order')}</h2><ul class="parts" id="parts"></ul><div class="row fld"><label>${T('ren.sep')}<select class="inp" data-r="sep">${ropt('sep', [['_', t('ren.sline')], ['-', t('ren.sdash')], ['.', t('ren.sdot')], [' ', t('ren.ssp')], ['', t('ren.sno')]])}</select></label><label>${T('ren.ext')}<select class="inp" data-r="ext">${ropt('ext', [['', t('ren.e')], ['lower', t('ren.elow')], ['upper', t('ren.eup')]])}</select></label></div></div><div><div class="box" id="rprev"></div><label class="row" style="margin-top:12px;font-size:13.5px">${T('ren.clash')}<select class="inp" data-r="clash" style="flex:0 1 260px">${ropt('clash', [['num', t('ren.cnum')], ['skip', t('ren.cskip')]])}</select></label></div></div><div class="end" id="rend"></div>`, true); drawCut(); drawParts(); await drawRename();
}
function drawCut() { $('#cutbox').innerHTML = `<div class="cutrow"><select class="inp" data-r="cut" aria-label="${t('ren.cut')}">${ropt('cut', [['', t('ren.c')], ['left', t('ren.cleft')], ['right', t('ren.cright')], ['range', t('ren.crange')]])}</select>${R.cut === 'range' ? `${rnum('ca', t('ren.ca'))}<span>${T('ren.ca')}</span>${rnum('cb', t('ren.cb'))}<span>${T('ren.cb')}</span>` : R.cut ? `${rnum('cn', t('ren.cn'))}<span>${T('ren.cn')}</span>` : ''}</div>${R.cut ? `<p class="help">${T('ren.cutp')}</p>` : ''}` }
function drawParts() {
  const c = { date: `<select class="inp" data-r="date" aria-label="${t('ren.date')}">${ropt('date', [['shot', t('col.shot')], ['made', t('col.made')], ['mod', t('col.mod')]])}</select><select class="inp" data-r="fmt" aria-label="${t('ren.fmt')}">${ropt('fmt', [['YYYY-MM-DD', '2026-10-09'], ['YYYYMMDD', '20261009'], ['YYMMDD', '261009']])}</select>`, text: `<input class="inp" data-r="text" value="${esc(R.text)}" placeholder="${esc(t('ren.textp'))}" aria-label="${t('ren.text')}">`, num: `<label>${T('ren.from')}${rnum('from', t('ren.from'), 99999)}</label><label>${T('ren.dig')}${rnum('dig', t('ren.dig'), 6)}</label>`, keep: `<span class="mute">${T('ren.keepp')}</span>` };
  $('#parts').innerHTML = R.order.map((k, i) => { const n = t(PART[k][1]); return `<li data-part="${k}" class="${R[PART[k][0]] ? '' : 'offp'}"><span class="grip" draggable="true" data-grip="${k}">${ic('grip')}</span><label class="ck"><input type="checkbox" data-r="${PART[k][0]}" ${R[PART[k][0]] ? 'checked' : ''}>${T(PART[k][1])}</label><div class="ctl">${c[k]}</div><button class="ib" data-a="partmv" data-v="${k}|-1" aria-label="${n} ${t('rib.up')}" title="${t('rib.up')}" ${i ? '' : 'disabled'}>${ic('up')}</button><button class="ib dn" data-a="partmv" data-v="${k}|1" aria-label="${n} ${t('rib.down')}" title="${t('rib.down')}" ${i < 3 ? '' : 'disabled'}>${ic('up')}</button></li>` }).join('');
}
const setPart = (k, on) => { R[k] = on; const c = D.querySelector(`#parts [data-r=${k}]`); if (c) { c.checked = on; c.closest('li').classList.toggle('offp', !on) } };
const rule = () => ({ ...R, ...Object.fromEntries(['cn', 'ca', 'cb', 'from', 'dig'].map(k => [k, Math.max(0, Math.floor(+R[k] || 0))])) });
const cutMark = p => { const c = [...p.from]; return p.y > p.x ? esc(c.slice(0, p.x).join('')) + `<del>${esc(c.slice(p.x, p.y).join(''))}</del>` + esc(c.slice(p.y).join('')) : esc(p.from) };
async function drawRename() {
  const my = ++rN, r = await invoke('rename_plan', { paths: rP, rule: rule() }); if (my !== rN || !$('#rprev')) return; const b = $('#rprev'), y = b.scrollTop;
  b.innerHTML = `<table style="min-width:440px;table-layout:fixed;width:100%"><colgroup><col style="width:42%"><col><col style="width:110px"></colgroup><thead><tr><th>${T('ren.now')}</th><th>${T('ren.new')}</th><th>${T('log.r')}</th></tr></thead><tbody>${r.rows.map(x => { const pic = thumb({ kind: x.kind, path: x.path }, 64); return `<tr class="r"><td><span class="fn">${pic ? `<span class="th">${pic}</span>` : ic(FIC[x.kind] || 'file')}<span class="cut" title="${esc(x.from)}">${cutMark(x)}</span></span></td><td class="cut" title="${esc(x.to)}"><b style="font-weight:620">${esc(x.to)}</b></td><td><span class="${['num', 'skip', 'empty', 'bad'].includes(x.st) ? 'bad' : 'mute'}">${T('ren.st.' + x.st)}</span></td></tr>` }).join('')}</tbody></table>${r.all > r.rows.length ? `<p class="help" style="padding:0 12px 12px">${T('log.more', { n: num(r.rows.length) })}</p>` : ''}`; b.scrollTop = y;
  $('#rend').innerHTML = `<span class="mute grow" style="font-size:13.5px">${T('ren.foot')}</span><button class="btn primary" data-a="dorename" ${r.n ? '' : 'disabled'}>${doT(r.n, 'c.rename1')}</button>`;
}
D.addEventListener('input', e => {
  const k = e.target.dataset.r; if (!k) return; const c = e.target.type === 'checkbox'; R[k] = c ? e.target.checked : e.target.value; if (c) setPart(k, R[k]); else if (e.target.closest('#parts')) setPart(PART[e.target.closest('li').dataset.part][0], true);
  if (k === 'cut') { drawCut(); D.querySelector('[data-r=cut]').focus() } if ((k === 'find' && R.find) || (k === 'cut' && R.cut)) setPart('keep', true); clearTimeout(rT); rT = setTimeout(drawRename, 90);
});
D.addEventListener('dragstart', e => { const g = e.target.closest?.('[data-grip]'); if (g) { e.stopPropagation(); e.dataTransfer.setData('text/plain', g.dataset.grip); e.dataTransfer.effectAllowed = 'move'; rG = g.dataset.grip } });
let rG = null; const rTo = e => rG && e.target.closest?.('#parts li');
D.addEventListener('dragover', e => { const l = rTo(e); if (!l) return; e.preventDefault(); e.stopPropagation(); const a = R.order.indexOf(rG), b = R.order.indexOf(l.dataset.part); if (a !== b) { R.order.splice(b, 0, ...R.order.splice(a, 1)); drawParts(); clearTimeout(rT); rT = setTimeout(drawRename, 90) } });
D.addEventListener('drop', e => { if (rG) { e.preventDefault(); e.stopPropagation(); rG = null } }); D.addEventListener('dragend', () => rG = null);

Object.assign(A, {
  favopen: v => openFile(v), unfav: v => setFav([v], false), favtab: v => { const f = LV.favs; f.kind = v; if (byGrp() && f.sort[0] === 'grp') f.sort = ['name', true]; load() },
  tagfind: v => { LV.tags.on = [v]; S.view === 'tags' ? load() : go('tags') }, tagpick: v => { const l = LV.tags; l.on = l.on.includes(v) ? l.on.filter(x => x !== v) : [...l.on, v]; l.q = ''; l.open = false; load() }, tagclear: () => { LV.tags.on = []; load() }, tddtoggle: () => { tddShow(!LV.tags.open); $('#tq').focus() },
  tagmenu: (v, b) => { const r = b.getBoundingClientRect(); popup(tagMenu([v]), r.left, r.bottom + 4) }, tagadd: () => { addTag(); $('#tagin').focus() }, tagon: v => { const x = TG.tags[v]; x.on = x.on === 1 ? 0 : 1; drawTags() }, tagdel: v => { TG.gone.push(TG.tags[v].t); TG.tags.splice(v, 1); drawTags() },
  mdir: v => { pickMulti(v); load() }, mdeep: () => { LV.multi.deep = !LV.multi.deep; load() }, mclear: () => { LV.multi.at.clear(); setCfg('multi', []); load() }, mtw: async p => { await chkTwist(LV.multi, p); drawPick() },
  utab: v => { LV.usage.tab = v; LV.usage.dir = ''; cSort(); S.sel.clear(); draw(); if (isList()) load() }, udir: v => { LV.usage.dir = v; S.sel.clear(); draw(); if (v) load() },
  partmv: v => { const [k, d] = v.split('|'), i = R.order.indexOf(k), j = i + +d; [R.order[i], R.order[j]] = [R.order[j], R.order[i]]; drawParts(); D.querySelector(`[data-v="${v}"]:not(:disabled)`)?.focus(); drawRename() },
  dorename: async (_, b) => { b.disabled = true; const { find, rep, cut, ...keep } = R; setCfg('ren', keep); try { await invoke('rename_go', { paths: rP, rule: rule() }); D.close(); S.sel.clear() } catch (e) { toast(reason(e)); b.disabled = false } },
});
