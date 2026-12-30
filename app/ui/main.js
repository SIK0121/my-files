'use strict';
/* ---------- 상태 ---------- */
const DEFAULT_RIBBON = ['undo', 'copyto', 'move', 'dup', 'rename', 'trash'], ROW = 38, MAX = 780000;
const S = { view: 'files', tabs: [{}], tab: 0, path: '', back: [], q: '', sort: ['name', true], group: false, sel: new Map(), anchor: -1, cur: -1, open: new Map(), kids: {},
  seq: 0, count: 0, dirs: 0, files: 0, size: 0, start: 0, rows: [], err: '', index: null, scan: { phase: 'idle', on: false }, narrow: [false, false],
  drives: [], known: [], cloud: [], langs: [], version: '', set: {} };
const DEF = { lastTo: '', lang: '', mode: 'system', ribbon: DEFAULT_RIBBON, cols: ['size', 'type', 'made', 'shot'], tree: true, side: true, treew: 236, sidew: 288, dup: { on: false, dirs: [] }, hidden: false, close: '', drives: {}, zoom: 1, favshut: false };
const cfg = k => S.set[k] ?? DEF[k];
let saveT = 0;
function setCfg(k, v) { S.set[k] = v; clearTimeout(saveT); saveT = setTimeout(saveNow, 300) }
const saveNow = () => { clearTimeout(saveT); saveT = 0; return invoke('save', { value: S.set }).catch(() => toast(t('e.save'))) };

/* ---------- 드라이브와 개인 폴더 ---------- */
const driveOf = p => S.drives.find(d => within(p, d.path));
const knownOf = p => S.known.filter(k => within(p, k[1])).sort((a, b) => b[1].length - a[1].length)[0];
const driveName = (d, s = t) => `${d.label || s('d.' + d.kind)} (${d.letter})`;
const DIC = { fixed: 'drive', removable: 'usb', network: 'net', cd: 'drive' }, KIC = { desktop: 'desktop', documents: 'doc', downloads: 'download', pictures: 'image', music: 'music', videos: 'video' };
const FIC = { image: 'image', video: 'video', music: 'music', doc: 'doc', text: 'doc', pdf: 'pdf', sheet: 'sheet', zip: 'zip', app: 'app', folder: 'folder' };
/* 화면에 보이는 위치: 개인 폴더 안이면 "Windows (C:) › 사진 › 2026"처럼 줄여 보여 줍니다 */
function crumbs(p, s = t) {
  const d = driveOf(p), k = knownOf(p), out = d ? [[driveName(d, s), d.path]] : [], from = k ? k[1] : d ? d.path : '';
  if (k) out.push([s('k.' + k[0]), k[1]]);
  const rest = p.slice(from.length).split(/[\\/]/).filter(Boolean); let at = from.replace(/[\\/]+$/, '');
  for (const r of rest) { at = at ? at + SEP(p) + r : r; out.push([r, at]) }
  return out;
}
const nameOf = p => { const c = crumbs(p); return c.length ? c[c.length - 1][0] : p }, where = (p, s = t) => crumbs(p, s).map(c => c[0]).join(' › ');
const iconOf = p => { const k = S.known.find(k => same(k[1], p)), d = S.drives.find(d => same(d.path, p)); return k ? KIC[k[0]] : d ? DIC[d.kind] : 'folder' };
const cloudy = p => S.cloud.some(c => within(p, c));

/* ---------- 기능 목록: 메뉴, 리본, 단축키가 함께 씁니다. ---------- */
const CMD = {}, CATS = [];
const cat = (name, o) => { CATS.push([name, Object.keys(o)]); for (const k in o) { const [icon, key, fn, off] = o[k]; CMD[k] = { id: k, w: 'c.' + k, icon, key, get off() { return !!off?.() }, get label() { return t('c.' + k) }, get short() { return KO['c.' + k + '.s'] ? t('c.' + k + '.s') : t('c.' + k).replace(/\.{3}$/, '') }, run: fn } } };
const need2 = fn => () => need(fn)();
cat('m.file', { open: ['open', 'Enter', () => openSel()], reveal: ['folderopen', '', () => reveal()], newtab: ['plus', 'Ctrl+T', () => openTab(S.path)], closetab: ['x', 'Ctrl+W', () => closeTab(S.tab)], newfolder: ['newfolder', 'Ctrl+Shift+N', () => newFolder()], move: ['move', '', () => dlgTo(true)()], copyto: ['copy', '', () => dlgTo(false)()], dup: ['dup', '', () => doDup()], shortcut: ['link', '', () => doLink()], zip: ['zip', '', () => dlgZip()], unzip: ['zip', '', () => dlgUnzip()], trash: ['trash', 'Delete', () => S.view === 'dupes' ? dupTrash() : trash()], purge: ['purge', 'Shift+Delete', () => purge()] });
cat('m.edit', { undo: ['undo', 'Ctrl+Z', () => undo(false)], redo: ['redo', 'Ctrl+Y', () => undo(true)], cut: ['cut', 'Ctrl+X', () => clip(true)()], copy: ['copy', 'Ctrl+C', () => clip(false)()], paste: ['paste', 'Ctrl+V', () => paste()], all: ['checks', 'Ctrl+A', () => selectAll()], rename1: ['rename', 'F2', () => rename1()], rename: ['rename', 'Ctrl+Shift+R', () => dlgRename()], fav: ['star', 'Ctrl+D', () => favItem().run()], tag: ['tag', '', need2(l => dlgTags(l))], protect: ['shield', '', () => doProtect()] });
cat('m.view', { refresh: ['refresh', 'F5', () => refresh()], group: ['group', '', () => { S.group = !S.group; load() }], tree: ['tree', '', () => { setCfg('tree', !paneOn('tree')); S.narrow[0] = false; draw() }], preview: ['preview', '', () => { setCfg('side', !paneOn('side')); S.narrow[1] = false; draw() }], hidden: ['eye', '', () => { setCfg('hidden', !cfg('hidden')); S.kids = {}; refresh() }], dual: ['columns', '', () => setDual(!S.dual), () => S.view !== 'files'] });
cat('m.organize', { dupes: ['files', '', () => goDupes(false)], similar: ['image', '', () => goDupes(true)], compare: ['compare', '', () => go('compare')], usage: ['usage', '', () => go('usage')], emptydirs: ['folder', '', () => dlgClean('empty')], broken: ['link', '', () => dlgClean('broken')], installers: ['app', '', () => dlgClean('setup')], rules: ['rules', '', () => dlgRule()], schedule: ['schedule', '', () => dlgPlan()], newbundle: ['macro', '', () => dlgBundle()] });
cat('m.convert', { convert: ['convert', '', () => dlgConvert()], pdfmerge: ['pdf', '', () => dlgPdfMerge()], pdfsplit: ['pdf', '', () => dlgPdfSplit()] });
cat('cat.tools', { queue: ['history', '', () => { jopen = true; $('#jobs').dataset.sig = ''; drawJobs() }], quick: ['search', '', () => invoke('quick_show')], saveopened: ['camera', '', () => S.view === 'opened' ? saveOpen() : go('opened')], inuse: ['lock', '', () => dlgInuse()], relink: ['link', '', () => dlgRelink()], backup: ['save', '', () => dlgBackup()], restore: ['folderopen', '', () => dlgRestore()], firstscan: ['scan', '', () => { S.scan.on = true; drawScan() }], ribbon: ['ribbon', '', () => dlgRibbon()], settings: ['settings', 'Ctrl+,', () => dlgSettings()], about: ['info', '', () => dlgAbout()], update: ['download', '', () => newsCheck()] });
const run = id => CMD[id].off || CMD[id].run();

const radio = (items, cur, set) => items.map(([v, w]) => ({ w, check: v === cur(), run: () => set(v) }));
const COLS = ['size', 'type', 'mod', 'made', 'shot', 'tags'];
const setSort = (k, asc) => { if (S.view === 'files') S.sort = [k, asc]; else if (LV[S.view]) LV[S.view].sort = [k, asc]; load() };
const sortMenu = () => [...radio(['name', ...COLS.filter(k => k !== 'tags')].map(k => [k, 'col.' + k]), () => sortNow()[0], v => setSort(v, true)), '-', ...radio([[true, 'asc'], [false, 'desc']], () => sortNow()[1], v => setSort(sortNow()[0] || 'name', v))];
const groupMenu = () => radio([[false, 'none'], [true, 'bymonth']], () => S.group, v => { S.group = v; load() });
const setMode = v => { setCfg('mode', v); localStorage.setItem('mode', v); applyMode() };
const applyMode = () => { const r = document.documentElement.dataset, m = cfg('mode'); m === 'system' ? delete r.mode : r.mode = m };
const setZoom = z => { setCfg('zoom', Math.min(1.6, Math.max(.8, Math.round(z * 10) / 10))); fit(); refresh() };
const fullscreen = async () => WIN.setFullscreen(!await WIN.isFullscreen());
/* 다른 화면으로 가면 선택을 비웁니다. 안 보이는 파일이 지워지는 일이 없도록 합니다 */
const go = v => { if (S.view !== v) { S.sel.clear(); S.cur = S.anchor = -1; S.count = S.dirs = S.files = S.size = 0; S.rows = []; S.err = ''; if (v === 'usage') LV.usage.dir = '' } if (v === 'usage') LV.usage.back = false; S.view = v; S.scan.on = false; draw(); if (isList()) return load(v === 'files').then(load2) };
const VIEWS = [['overview', 'overview'], ['favs', 'star'], ['files', 'folder'], ['compare', 'compare'], ['multi', 'folders'], ['dupes', 'files'], ['tags', 'tag'], ['prots', 'shield'], ['usage', 'usage'], ['opened', 'camera'], ['plans', 'schedule'], ['logs', 'history']];
const MENUS = () => [
  ['m.file', ['newtab', ...(S.tabs.length > 1 ? ['closetab'] : []), '-', 'open', 'reveal', '-', { w: 'new', icon: 'plus', sub: ['newfolder', 'shortcut'] }, '-', 'move', 'copyto', 'dup', '-', 'zip', 'unzip', '-', 'trash', 'purge']],
  ['m.edit', ['undo', 'redo', '-', 'cut', 'copy', 'paste', 'all', '-', 'rename1', 'rename', '-', tagItem(), favItem(), protItem()]],
  ['m.view', ['refresh', { w: 'sort', icon: 'filter', sub: sortMenu() }, { w: 'groupby', icon: 'group', sub: groupMenu() }, { w: 'columns', icon: 'columns', sub: COLS.map(k => ({ w: 'col.' + k, check: cfg('cols').includes(k), run: () => { const c = cfg('cols'); setCfg('cols', c.includes(k) ? c.filter(x => x !== k) : COLS.filter(x => x === k || c.includes(x))); load(true) } })) }, '-', { ...item('tree'), check: paneOn('tree') }, { ...item('preview'), check: paneOn('side') }, { ...item('hidden'), check: cfg('hidden') }, { ...item('dual'), check: !!S.dual }, '-', { w: 'mode', sub: radio(['system', 'light', 'dark'].map(k => [k, 'mode.' + k]), () => cfg('mode'), setMode) }, { w: 'c.zoomin', key: 'Ctrl++', run: () => setZoom(cfg('zoom') + .1) }, { w: 'c.zoomout', key: 'Ctrl+-', run: () => setZoom(cfg('zoom') - .1) }, { w: 'c.fullscreen', key: 'F11', run: fullscreen }]],
  ['m.organize', ['dupes', 'similar', 'compare', 'usage', '-', 'rules', { w: 'clean.t', icon: 'broom', sub: ['emptydirs', 'broken', 'installers'] }, { w: 'bu.tab', icon: 'macro', sub: bundleMenu() }, '-', 'schedule']],
  ['m.convert', ['convert', '-', 'pdfmerge', 'pdfsplit']],
  ['m.window', [...VIEWS.map(([v, i]) => ({ w: 'v.' + v, icon: i, run: () => go(v) })), '-', { w: 'min', run: () => WIN.minimize() }, { w: 'close', key: 'Alt+F4', run: () => WIN.close() }]],
  ['m.tools', ['ribbon', 'queue', 'firstscan', 'quick', '-', 'inuse', 'relink', '-', 'backup', 'restore', '-', 'about', ...(S.store ? [] : ['update']), 'settings', '-', { w: 'c.exit', key: 'Ctrl+Q', run: () => quit() }]],
];
const item = id => { const c = CMD[id]; return { id, w: c.w, icon: c.icon, key: c.key, label: c.label, off: c.off, run: c.run } };
const protItem = (l = [...S.sel.keys()]) => ({ ...item('protect'), w: allProt(l) ? 'prot.del' : 'c.protect' });
const quit = async sure => { if (busyJobs() && sure !== true) return dlgClose(true); if (saveT) await saveNow(); invoke('quit') };

/* ---------- 리본 ---------- */
const pinItem = id => cfg('ribbon').includes(id) ? { w: 'rib.del', icon: 'minus', run: () => setRibbon(cfg('ribbon').filter(x => x !== id)) } : { w: 'rib.add', icon: 'plus', run: () => setRibbon([...cfg('ribbon'), id]) };
const setRibbon = a => { setCfg('ribbon', a); drawRibbon(); if ($('#ord')) drawOrd() };
/* 리본에는 아이콘만 두고 이름은 마우스를 올리면 보입니다. 이름의 길이가 달라도 배치가 같습니다 */
const tipped = s => `aria-label="${esc(s)}" data-tip="${esc(s)}"`;
const rb = (id, extra = '', on = false) => { const c = CMD[id]; return `<button class="rb${on ? ' on' : ''}" data-a="cmd" data-v="${id}" ${tipped(c.short + (c.key ? ` (${c.key})` : ''))} ${c.off ? 'disabled' : ''} ${extra}>${ic(c.icon)}</button>` };
const CTX = { plans: ['schedule', 'rules', 'newbundle'], opened: [['snref', 'refresh', 'c.refresh'], ['snadd', 'plus', 'sn.add'], ['snsave', 'camera', 'c.saveopened.s']], favs: ['open', 'reveal', 'fav'], tags: ['open', 'reveal', 'tag'], multi: ['open', 'reveal', 'tag'], usage: ['open', 'reveal'], dupes: [['dupfind', 'scan', 'dup.again'], ['duppick', 'checks', 'dup.pick.s'], ['dupclear', 'x', 'nosel'], ['duptrash', 'trash', 'dup.del']] };
const rbx = ([a, icon, k]) => `<button class="rb" data-a="${a}" ${tipped(t(k))}>${ic(icon)}</button>`;
function drawRibbon() {
  const el = $('#ribbon'), pins = cfg('ribbon').filter(id => CMD[id]);
  el.innerHTML = `<div class="mine" role="toolbar">${pins.map(id => rb(id, `draggable="true" data-pin="${id}"`)).join('')}<button class="rb" data-a="morebtn" ${tipped(t('rib.more'))} hidden>${ic('more')}</button><button class="rb plus" data-a="cmd" data-v="ribbon" ${tipped(t('rib.t'))}>${ic('plus')}</button></div><div class="ctx" role="toolbar">${S.view === 'files' ? ['newfolder', 'convert', 'zip'].map(id => rb(id)).join('') + rb('group', '', S.group) : (CTX[S.view] || []).map(id => id.map ? rbx(id) : rb(id)).join('')}</div>`;
  const box = el.querySelector('.mine'), all = [...box.children], more = all.at(-2), w = b => b.offsetWidth + 2; let room = box.clientWidth - w(all.at(-1)); M.over = [];
  const btns = all.slice(0, -2); if (btns.reduce((n, b) => n + w(b), 0) > room) { more.hidden = false; room -= w(more); let used = 0; for (const b of btns) { used += w(b); if (used > room) { b.hidden = true; M.over.push(b.dataset.pin) } } }
}
function dlgRibbon() {
  dlg(t('rib.t'), `<div class="split" style="grid-template-columns:minmax(0,1fr) minmax(0,1fr)"><div><h2>${T('rib.can')}</h2><div class="find" style="margin-bottom:8px">${ic('search')}<input class="inp" id="fq" type="search" placeholder="${esc(t('rib.find'))}"></div><div class="box cat" id="cat" style="height:376px;padding:4px"></div></div><div><h2>${T('rib.order')}</h2><p class="help" style="height:42px;margin:0">${T('rib.help')}</p><div class="box" style="height:376px"><ul class="ord" id="ord"></ul></div></div></div><div class="end"><button class="btn" data-a="ribreset">${T('rib.reset')}</button><span class="grow mute" style="font-size:13.5px">${T('rib.now')}</span><button class="btn primary" data-a="dclose">${T('done')}</button></div>`, true);
  drawCat(''); drawOrd(); $('#fq').oninput = e => drawCat(e.target.value.trim());
}
function drawCat(q) { const y = $('#cat').scrollTop; $('#cat').innerHTML = CATS.map(([n, ids]) => { const a = ids.filter(i => i !== 'ribbon' && low(CMD[i].label + CMD[i].short).includes(low(q))); return a.length ? `<h3>${T(n)}</h3>${a.map(i => `<label><input type="checkbox" data-a="ribck" data-v="${i}" ${cfg('ribbon').includes(i) ? 'checked' : ''}>${ic(CMD[i].icon)}<span>${esc(CMD[i].label.replace('...', ''))}</span></label>`).join('')}` : '' }).join('') || `<div class="empty"><b>${T('empty.q')}</b></div>`; $('#cat').scrollTop = y }
function drawOrd() { const r = cfg('ribbon').filter(id => CMD[id]); $('#ord').innerHTML = r.map((id, i) => `<li draggable="true" data-pin="${id}">${ic('grip')}${ic(CMD[id].icon)}<span class="grow cut">${esc(CMD[id].short)}</span><button class="ib" data-a="ribmv" data-v="${i}|-1" title="${t('rib.up')}" ${i ? '' : 'disabled'}>${ic('up')}</button><button class="ib" data-a="ribmv" data-v="${i}|1" title="${t('rib.down')}" ${i < r.length - 1 ? '' : 'disabled'}>${ic('up').replace('<svg', '<svg style="transform:rotate(180deg)"')}</button><button class="ib" data-a="ribrm" data-v="${id}" title="${t('rib.rm')}">${ic('x')}</button></li>`).join('') || `<div class="empty">${T('rib.none')}</div>` }

/* ---------- 화면 틀 ---------- */
const paneOn = k => cfg(k) && !S.narrow[k === 'tree' ? 0 : 1];
function drawFrame() {
  $('#titlebar').innerHTML = `${logo(18)}<span>Filebrook</span><div class="win"><button aria-label="${t('min')}" data-a="win" data-v="minimize">${ic('min')}</button><button aria-label="${t('max')}" data-a="win" data-v="toggleMaximize">${ic('max', 'mx')}${ic('dup', 'rs')}</button><button aria-label="${t('close')}" data-a="win" data-v="close">${ic('x')}</button></div>`;
  $('#rail').innerHTML = VIEWS.map(([v, i]) => `<button data-a="go" data-v="${v}" aria-label="${esc(t('v.' + v))}" data-tip="${esc(t('v.' + v))}" aria-current="${S.view === v}">${ic(i)}</button>`).join('') + `<span class="grow"></span>${gear()}`; $('#wtop').innerHTML = ['files', 'multi'].includes(S.view) ? vhead(S.view) : ''; drawNews();
}
function draw() { drawFrame(); drawMenubar(); drawRibbon(); drawFtabs(); drawTree(); if (isList()) { drawMain(); paint(); on2(() => { drawMain(); paint() }) } else { $('#main').innerHTML = ''; VIEWF[S.view]() } drawSide(); drawStatus(); drawScan() }

/* 탐색 창: 펼칠 때 하위 폴더를 읽습니다 */
async function readKids(p) { try { S.kids[low(p)] = await invoke('subdirs', { path: p, hidden: cfg('hidden') }) } catch { S.kids[low(p)] = [] } }
async function twist(p) { const k = low(p); if (S.open.has(k)) S.open.delete(k); else { S.open.set(k, p); if (!S.kids[k]) await readKids(p) } drawTree() }
async function unfold(p) { for (const [, at] of crumbs(p).slice(0, -1)) { S.open.set(low(at), at); if (!S.kids[low(at)]) await readKids(at) } }
/* 폴더 나무. 폴더 화면, 모아보기, 대상 폴더 고르기가 함께 씁니다. open은 펼친 폴더, twist는 펼치는 동작, row는 화면마다 다른 한 줄의 내용입니다. */
function dirTree(open, twist, row, drives = S.drives) {
  const node = (n, p, icon, lv, more, hid, on) => {
    const k = low(p), o = open.has(k), r = row(p, k, `${ic(icon)}<span class="cut">${esc(n)}</span>`, hid, on), own = lv ? [] : S.known.filter(x => driveOf(x[1])?.path === p);
    const kids = o ? own.map(([id, at]) => node(t('k.' + id), at, KIC[id], lv + 1, S.kids[low(at)]?.length !== 0, false, r.on)).join('') + (S.kids[k] || []).filter(x => !own.some(y => same(y[1], x.path))).map(x => node(x.name, x.path, 'folder', lv + 1, x.more, x.hidden, r.on)).join('') : '';
    return `<div class="node${r.cls}" ${r.attr || ''} style="padding-left:${lv * 14}px">${more ? `<button class="tw${o ? ' o' : ''}" data-a="${twist}" data-v="${esc(p)}" aria-label="${esc(t(o ? 'collapse' : 'expand', { n }))}" aria-expanded="${o}">${ic('chev')}</button>` : '<span class="tw"></span>'}${r.html}</div>${kids}`;
  };
  return drives.map(d => node(driveName(d), d.path, DIC[d.kind], 0, true)).join('');
}
/* 왼쪽 경로 영역은 폴더 탭과 모아보기 탭이 자리와 너비를 함께 씁니다. 모아보기 탭의 내용은 drawPick이 그립니다. */
function treeW(w = cfg('treew')) { const v = Math.round(Math.max(220, Math.min($('#work').clientWidth - (sideOn() ? 220 : 0) - 380, w))); $('#tree').style.width = v + 'px'; $('#tsizer').setAttribute('aria-valuenow', v); sideW(); return v }
function drawTree() {
  const el = $('#tree'); el.hidden = $('#tsizer').hidden = !(S.view === 'multi' || S.view === 'files' && paneOn('tree')); if (el.hidden) return; treeW(); if (S.view === 'multi') return; const now = S.q ? '' : low(S.path); let hit = false;
  const row = (p, k, name, hid) => { const cur = k === now && !hit; if (cur) hit = true; return { cls: (cur ? ' cur' : '') + (hid ? ' hid' : ''), attr: `data-d="${esc(p)}"`, html: `<button class="nm" data-a="dir" data-v="${esc(p)}">${name}${S.cloud.some(c => same(c, p)) ? `<span class="od">${ic('cloud')}</span>` : ''}${S.prot.some(x => same(x, p)) ? shd() : ''}</button>` } };
  el.innerHTML = `<div class="mh"><b>${T('pc')}</b><span class="grow"></span><button class="ib" data-a="cmd" data-v="tree" title="${t('c.tree')}">${ic('tree')}</button></div><div class="tl">${dirTree(S.open, 'twist', row)}<div class="node tn"><span class="tw"></span><button class="nm" data-a="go" data-v="trash">${ic('trash')}<span class="cut">${T('v.trash')}</span></button></div></div>`; const b = $('#tree .tl'); b.scrollTop = S.treeY || 0; b.onscroll = () => S.treeY = b.scrollTop;
}

/* ---------- 파일 목록: 보이는 줄만 그립니다 ---------- */
const W = { size: 88, type: 136, mod: 116, made: 116, shot: 116, path: 190, tags: 210, grp: 160 };
const LCOLS = { favs: () => byGrp() ? ['path', 'size', 'type', 'mod'] : LV.favs.kind === 'dir' ? ['grp', 'path'] : ['grp', 'path', 'size', 'type', 'mod'], tags: () => ['tags', 'path', 'type', 'size'], multi: () => ['path', 'type', 'mod', 'size'], usage: () => ['path', 'type', LV.usage.tab === 'cond' && CD.how === 'made' ? 'made' : 'mod', 'size'] };
const colW = k => S.view === 'usage' && k === 'size' ? 240 : S.view !== 'files' && k === 'path' ? (S.view === 'multi' ? 180 : 250) : W[k];
const colsNow = () => S.view !== 'files' ? LCOLS[S.view]?.() || [] : S.dual ? ['size', 'mod'] : S.q ? ['path', ...cfg('cols').filter(c => ['size', 'type'].includes(c))] : cfg('cols');
const wide = c => c.length + (S.view === 'favs' ? 3 : 2);
const tri = d => `<svg class="tri" viewBox="0 0 9 14" aria-hidden="true"><path class="${d === 1 ? 'on' : ''}" d="M4.5 0 9 5.6H0z"/><path class="${d === -1 ? 'on' : ''}" d="M4.5 14 0 8.4h9z"/></svg>`;
const files = () => `<div class="bar"><button class="ib" data-a="backdir" title="${t('back')} (Alt+←)" ${S.back.length ? '' : 'disabled'}>${ic('back')}</button><button class="ib" data-a="updir" title="${t('up')} (Alt+↑)" ${!S.q && parent(S.path) ? '' : 'disabled'}>${ic('up')}</button><div class="crumb">${crumbs(S.path).map(([n, p]) => `<button class="cut" data-a="dir" data-v="${esc(p)}">${esc(n)}</button>`).join(ic('chev'))}</div><div class="find">${ic('search')}<input class="inp" id="q" type="search" placeholder="${esc(t(S.dual ? 'search.s' : 'search'))}" value="${esc(S.q)}"></div>${S.dual ? '' : `<label class="ck" title="${esc(t('text.h'))}"><input type="checkbox" data-a="intext" ${S.inText ? 'checked' : ''}>${T('text')}</label>`}${S.dual && S.pane ? `<button class="ib" data-a="dswap" title="${t('dual.swap')}">${ic('swap')}</button><button class="ib" data-a="cmd" data-v="dual" title="${t('dual.close')}">${ic('x')}</button>` : ''}</div>`;
function drawMain() {
  const c = colsNow(), st = S.view === 'favs' ? 40 : 0, [sk, sa] = sortNow(), was = document.activeElement, id = was?.closest?.('#main') && ['q', 'mq', 'tq'].includes(was.id) ? was.id : '', at = id ? was.selectionStart : 0, text = id ? was.value : ''; if (id === 'tq') LV.tags.q = text;
  const list = `<div class="list" id="flist" tabindex="0"><table style="min-width:${36 + st + (S.view === 'multi' ? 200 : 230) + c.reduce((n, k) => n + colW(k), 0)}px"><colgroup><col style="width:36px">${st ? '<col style="width:40px">' : ''}<col>${c.map(k => `<col style="width:${colW(k)}px">`).join('')}</colgroup><thead><tr><th class="c"><input type="checkbox" data-a="ckall" aria-label="${t('selectall')}"></th>${st ? '<th class="c"></th>' : ''}${['name', ...c].map(k => `<th class="${k === 'size' && S.view !== 'usage' ? 'n' : ''}" ${sk === k ? `aria-sort="${sa ? 'ascending' : 'descending'}"` : ''}>${k === 'tags' ? `<span style="padding:0 6px">${T('col.tags')}</span>` : `<button data-a="sort" data-v="${k}">${t('col.' + k)}${tri(sk === k ? (sa ? 1 : -1) : 0)}</button>`}</th>`).join('')}</tr></thead><tbody></tbody></table></div>`;
  paneEl().innerHTML = S.view === 'files' ? files() + list : LHEAD[S.view](list); lafter();
  const i = id && $('#' + id); if (i) { i.value = text; i.focus(); i.setSelectionRange(at, at) }
  $('#flist').onscroll = e => e.target.id === 'flist' ? scrolled() : scroll2();
}
const thumb = (r, px) => ['image', 'video'].includes(r.kind) ? `<img data-k="${FIC[r.kind]}" src="http://thumb.localhost/${px}/${encodeURIComponent(r.path)}" alt="" draggable="false">` : '';
const day = s => s.slice(0, 10);
const cell = { size: r => r.dir ? (r.size ? size(r.size) : '') : size(r.size), type: r => esc(r.typ), mod: r => day(r.mod), made: r => day(r.made), shot: r => day(r.shot), path: r => S.view === 'files' ? esc(where(r.at)) : `<button class="lnk cut" data-a="dir" data-v="${esc(r.at)}" title="${esc(where(r.at))}">${esc(where(r.at))}</button>`, tags: r => tagCell(r.path), grp: r => grpCell(r.path) };
const hl = s => { const q = query(), i = q ? low(s).indexOf(low(q)) : -1; return i < 0 ? esc(s) : esc(s.slice(0, i)) + `<mark>${esc(s.slice(i, i + q.length))}</mark>` + esc(s.slice(i + q.length)) };
function rowHTML(r, i, c) {
  if (r.month) return `<tr class="g"><td colspan="${wide(c)}">${t('month', { y: r.month.slice(0, 4), m: +r.month.slice(5) })} <span class="mute">${T('count', { n: num(r.n) })}</span></td></tr>`;
  if (r.group != null) return grpRow(r, c);
  const on = S.sel.has(r.path), pic = r.gone ? '' : thumb(r, 64), fav = S.view === 'favs', name = `${pic ? `<span class="th">${pic}</span>` : ic(r.dir ? iconOf(r.path) : FIC[r.kind] || 'file')}<span class="cut" title="${esc(r.name)}"><b>${hl(r.dir ? nameOf(r.path) : r.name)}</b></span>${r.online ? `<span class="od" title="${t('online')}">${ic('cloud')}</span>` : r.pin ? `<span class="od" title="${t('od.keep')}">${ic('cloudok')}</span>` : ''}${byProt(r.path) ? shd() : ''}${chips(r.path)}`;
  return `<tr draggable="true" class="r${i === S.cur ? ' cur' : ''}${r.hidden || r.gone ? ' hid' : ''}" data-i="${i}" aria-selected="${on}"><td class="c"><input type="checkbox" data-a="ck" tabindex="-1" aria-label="${esc(t('selectit', { n: r.name }))}" ${on ? 'checked' : ''}></td>${fav ? `<td class="c"><button class="ib fst" data-a="unfav" data-v="${esc(r.path)}" title="${t('fav.del')}" aria-label="${esc(r.name)} ${t('fav.del')}">${ic('star')}</button></td>` : ''}<td>${fav && !r.gone ? `<button class="lnk fn" data-a="${r.dir ? 'dir' : 'favopen'}" data-v="${esc(r.path)}" title="${t('c.open')}">${name}</button>` : `<span class="fn">${name}</span>`}</td>${c.map(k => { const v = r.gone && k === 'path' ? `<span class="bad">${T('fav.gone')}</span>` : r.gone && k !== 'grp' ? '' : k === 'size' && S.view === 'usage' ? ubar(r.size, S.max) : cell[k](r); return `<td class="${k === 'size' && S.view !== 'usage' ? 'n' : ''}" ${k === 'type' || k === 'path' && S.view === 'files' ? `title="${v}"` : ''}>${v}</td>` }).join('')}</tr>`;
}
function paint() {
  const b = $('#flist tbody'); if (!b) return; const c = colsNow(), none = LNONE[S.view]?.(), n = Math.min(S.count, MAX), end = S.start + S.rows.length, sp = h => `<tr class="sp"><td colspan="${wide(c)}" style="height:${h * ROW}px"></td></tr>`;
  b.innerHTML = !S.count ? `<tr class="sp"><td colspan="${wide(c)}">${S.busy ? '' : S.err === 'noindex' ? `<div class="empty"><b>${T('search.need')}</b><br><button class="btn primary" data-a="cmd" data-v="firstscan">${T('search.go')}</button></div>` : none && !S.err ? `<div class="empty"><b>${T(none[0])}</b>${T(none[1])}</div>` : `<div class="empty"><b>${T(S.err ? 'e.' + S.err : S.q ? 'empty.q' : 'empty')}</b>${S.q && !S.err ? T('empty.qp') : ''}</div>`}</td></tr>` : (S.start ? sp(S.start) : '') + S.rows.map((r, i) => rowHTML(r, S.start + i, c)).join('') + (end < n ? sp(n - end) : '');
  markSel();
}
/* 선택 표시만 바꿉니다. 줄을 새로 만들면 두 번 클릭이 끊깁니다 */
function markSel() {
  for (const tr of $$('#flist tr.r')) { const i = +tr.dataset.i, r = rowAt(i), on = !!r && S.sel.has(r.path); tr.setAttribute('aria-selected', on); tr.classList.toggle('cur', i === S.cur); tr.classList.toggle('cutting', !!r && S.cut.has(r.path)); tr.querySelector('input').checked = on }
  const a = $('#flist [data-a=ckall]'), all = S.dirs + S.files; if (a) { a.checked = all > 0 && S.sel.size === all; a.indeterminate = S.sel.size > 0 && S.sel.size < all }
}
/* 도는 중에 또 부르면 끝난 뒤 한 번 더 돕니다. f가 true를 돌려줘도 한 번 더 돕니다. */
const oneRun = f => { let again = false; const run = async () => { if (run.busy) { again = true; return } run.busy = true; try { do { again = false; if (await f()) again = true } while (again) } finally { run.busy = false } }; return run };
/* 화면에 보이는 줄이 아직 없으면 어디부터 몇 줄을 읽을지 */
const missing = (l, x) => { const first = Math.floor(l.scrollTop / ROW), vis = Math.ceil(l.clientHeight / ROW); return first < x.start || Math.min(x.count, first + vis) > x.start + x.rows.length ? { start: Math.max(0, first - 15), count: vis + 30 } : null };
const scrolled = oneRun(async () => {
  const l = $('#flist'), at = l && missing(l, S); if (!at) return; const seq = S.seq, r = await invoke('rows', { seq, ...at }); if (seq !== S.seq) return true; if (!r) return;
  await dirSizes(r); S.start = at.start; S.rows = r; paint();
});
const openErr = e => ['denied', 'missing', 'noindex'].includes(e) ? e : 'other', opened = (r, err, start) => ({ err, count: r?.count || 0, dirs: r?.dirs || 0, files: r?.files || 0, size: r?.size || 0, hid: r?.hid || 0, max: r?.max || 0, rows: r?.rows || [], start: Math.min(start, r?.count || 0) });
/* 폴더의 크기는 첫 스캔 때 만든 목록에서 가져옵니다 */
async function dirSizes(rows) { const d = rows.filter(r => r.dir); if (!d.length || !S.index) return; (await invoke('sizes', { paths: d.map(r => r.path) })).forEach((s, i) => d[i].size = s || 0) }

let SEQ = 0;
/* 지금 폴더(또는 검색어)를 읽습니다. keep이면 보던 자리와 선택을 지킵니다 */
async function load(keep = false) {
  if (!isList()) return; textGo(); const seq = S.seq = ++SEQ, y = keep ? $('#flist')?.scrollTop || 0 : 0, start = Math.max(0, Math.floor(y / ROW) - 15), [key, asc] = sortNow(), home = S.view === 'files', from = src(); let r = null, err = '';
  S.busy = true;
  try { if (home || from) { r = await invoke('open', { ask: { seq, pane: S.pane, text: textOn(), src: from, kind: S.view === 'multi' ? LV.multi.kind : '', path: S.path, query: query(), key: key || '', asc, month: home && S.group && !S.q, hidden: cfg('hidden'), shot: colsNow().includes('shot'), start } }); if (!r) return; await dirSizes(r.rows) } } catch (e) { err = openErr(e) }
  if (seq !== S.seq) return; S.busy = false; if (!isList()) return;
  if (!keep) { S.sel.clear(); S.cur = S.anchor = -1 }
  Object.assign(S, opened(r, err, start));
  if (keep && S.sel.size) { const all = new Map((await invoke('keys', { seq, from: 0, to: MAX }) || []).map(k => [k[1], k])); if (seq !== S.seq) return; for (const p of S.sel.keys()) all.has(p) || S.sel.delete(p); if (S.sel.size === 1) S.cur = S.anchor = all.get([...S.sel.keys()][0])[0] }
  if (S.view === 'multi') LV.multi.kinds = r?.kinds || [];
  drawMain(); paint(); drawRibbon(); $('#flist').scrollTop = y; scrolled(); drawSide(); drawStatus();
}
async function openDir(p, push = true) {
  if (push && S.path && (!same(S.path, p) || S.q)) S.back.push(S.path); S.path = p; S.q = ''; clearTimeout(qT); if ($('#q')) $('#q').value = '';
  if (S.view !== 'files') S.view = 'files'; S.scan.on = false; drawFrame(); drawScan(); setCfg('last', p);
  const l = load(); await unfold(p); drawTree(); drawFtabs(); await l; $('#tree .cur')?.scrollIntoView({ block: 'nearest' });
}
async function refresh() { if (S.view !== 'files') return isList() ? load(true) : VIEWF[S.view]?.(); S.kids = {}; for (const p of [...S.open.values()]) await readKids(p); drawTree(); await load(true); await load2() }

/* ---------- 선택 ---------- */
const shd = () => `<span class="shd" title="${t('prot.now')}">${ic('shield')}</span>`;
const rowAt = i => S.rows[i - S.start], put = r => S.sel.set(r.path, [r.dir ? 0 : r.size, r.kind]);
const after = () => { markSel(); drawSide(); drawStatus() };
async function range(a, b) { const sel = S.sel, k = await invoke('keys', { seq: S.seq, from: Math.min(a, b), to: Math.max(a, b) }); (k || []).forEach(([, p, s, kind]) => sel.set(p, [s, kind])) }
async function pick(i, e) {
  const r = rowAt(i); if (!r?.path) return;
  if (e.shiftKey && S.anchor >= 0) { if (!e.ctrlKey) S.sel.clear(); await range(S.anchor, i) } else if (e.ctrlKey) { S.sel.has(r.path) ? S.sel.delete(r.path) : put(r); S.anchor = i } else { S.sel.clear(); put(r); S.anchor = i }
  S.cur = i; after();
}
async function selectAll() { if (!isList()) return; if (S.sel.size === S.dirs + S.files) S.sel.clear(); else await range(0, MAX); after() }
async function moveTo(i, e) {
  const l = $('#flist'), n = Math.min(S.count, MAX); if (!n) return; const step = i < S.cur ? -1 : 1; i = Math.max(0, Math.min(n - 1, i));
  const top = i * ROW, head = l.querySelector('thead').offsetHeight; if (top < l.scrollTop) l.scrollTop = top; else if (top + ROW > l.scrollTop + l.clientHeight - head) l.scrollTop = top + ROW - l.clientHeight + head;
  while (scrolled.busy) await new Promise(r => setTimeout(r, 8)); await scrolled();
  while (rowAt(i) && !rowAt(i).path) i += step; if (rowAt(i)) await pick(i, { shiftKey: e.shiftKey });
}
const one = () => S.sel.size === 1 ? S.rows.find(r => S.sel.has(r.path)) : null;
async function openFile(p) { try { await invoke('run_file', { path: p }) } catch (e) { toast(t(['denied', 'missing', 'noapp'].includes(e) ? 'e.' + e : 'e.other')) } }
async function openSel() { const l = [...S.sel]; if (!l.length) return; if (l.length === 1 && l[0][1][1] === 'folder') return openDir(l[0][0]); for (const [p, [, k]] of l.slice(0, 15)) k === 'folder' ? await openTab(p) : await openFile(p) }
async function reveal() { const p = targets()[0]; if (!p) return; await openDir(parent(p)); const k = (await invoke('keys', { seq: S.seq, from: 0, to: MAX }) || []).find(k => k[1] === p); if (k) await moveTo(k[0], {}) }

/* ---------- 미리 보기 창 ---------- */
let sideN = 0;
const SIDES = ['files', 'multi', 'tags', 'prots', 'usage'];
const star = p => `<button class="star${isFav(p) ? ' on' : ''}" data-a="sidefav" data-v="${esc(p)}" aria-label="${t('c.fav.s')}" aria-pressed="${isFav(p)}">${ic('star')}</button>`;
/* 너비는 경계선을 끌거나 화살표 키로 조절합니다. 그림은 보이는 크기에 맞는 것을 받습니다. */
const sidePx = () => [512, 1024].find(x => x >= $('#side').clientWidth * zoom() * devicePixelRatio) || 2048;
function sideW(w = cfg('sidew')) { const v = Math.round(Math.max(220, Math.min($('#work').clientWidth - $('#tree').offsetWidth - 380, w))); $('#side').style.width = v + 'px'; $('#sizer').setAttribute('aria-valuenow', v); return v }
const sidePic = () => { const i = $('#side .stage > img'), to = i && i.src.replace(/\/\d+\//, `/${sidePx()}/`); if (i && i.src !== to) i.src = to };
/* 찍은 장소: 한국어와 일본어는 큰 지역부터, 다른 언어는 작은 지역부터 적습니다. 자기 나라 이름은 적지 않습니다. */
function placeText(x) {
  if (!x) return t('unknown'); const l = document.documentElement.lang, big = ['ko', 'ja'].includes(l), at = `${x.lat.toFixed(4)}, ${x.lon.toFixed(4)}`; if (!x.cc) return at;
  const cc = { ko: 'KR', ja: 'JP', th: 'TH', id: 'ID' }[l] === x.cc ? '' : new Intl.DisplayNames(l, { type: 'region', style: ['HK', 'MO'].includes(x.cc) ? 'short' : 'long' }).of(x.cc), a = [...new Set([cc, x.area, x.town].filter(Boolean))]; return big ? a.join(' ') : a.reverse().join(', ');
}
/* 보여 줄 것. 폴더 탭은 고른 것이 없으면 지금 폴더를, 다른 탭은 목록 전체를 보여 줍니다. */
function sideWhat() {
  if (S.view === 'prots') { const l = S.pinfo || [], on = l.filter(x => S.psel?.has(x.path)); return { sel: new Map(on.map(x => [x.path, [x.size || 0, x.kind]])), r: on.length === 1 && { ...on[0], at: parent(on[0].path) || '' }, all: [l.filter(x => x.dir).length, l.filter(x => !x.dir).length, l.reduce((n, x) => n + (x.size || 0), 0)] } }
  if (S.view === 'usage' && !src()) return { sel: new Map(), r: S.upick && { path: S.upick, dir: true }, all: uDirs().length ? [uDirs().length, ...uDirs().reduce((a, x) => [a[0] + x.files, a[1] + x.size], [0, 0])] : null };
  return { sel: S.sel, r: one(), all: S.view === 'files' ? null : [S.dirs, S.files, S.size] };
}
const sideOn = () => paneOn('side') && SIDES.includes(S.view) && !(S.dual && S.view === 'files');
async function drawSide() {
  const el = $('#side'), n = ++sideN; el.hidden = $('#sizer').hidden = !sideOn(); if (el.hidden) return; sideW();
  const { sel, r, all } = sideWhat(), own = S.view === 'prots' || S.view === 'usage' && !src(), cnt = n => t('count', { n: num(n) });
  const acts = a => own ? `<div class="acts"><button class="btn sm" data-a="sideopen" data-v="${esc(r.path)}">${ic('open')}${esc(CMD.open.short)}</button><button class="btn sm" data-a="dupgo" data-v="${esc(r.path)}">${ic('folderopen')}${esc(CMD.reveal.short)}</button></div>` : `<div class="acts">${a.map(id => `<button class="btn sm" data-a="cmd" data-v="${id}">${ic(CMD[id].icon)}${esc(CMD[id].short)}</button>`).join('')}</div>`;
  const dl = l => `<dl class="num">${l.filter(Boolean).map(([a, b, tip]) => `<dt>${T(a)}</dt><dd ${tip ? `class="cut" title="${esc(tip)}"` : ''}>${typeof b === 'object' ? room(s => esc(where(b.at, s))) : esc(b)}</dd>`).join('')}</dl>`;
  if (sel.size > 1) { const k = {}; let s = 0; for (const [b, kind] of sel.values()) { s += b; k[kind] = (k[kind] || 0) + 1 } el.innerHTML = `<div class="stage">${ic('files')}</div><h2>${T('selected.t', { n: num(sel.size) })}</h2>${dl([['size.all', size(s)], ...Object.entries(k).map(([a, b]) => ['kind.' + a, cnt(b)])])}${own ? '' : acts(['copyto', 'move', 'rename', 'convert', 'zip', 'trash'])}`; return }
  if (r?.gone) return el.innerHTML = `<div class="stage">${ic('file')}</div><h2>${esc(base(r.path))}</h2><p class="bad">${T('w.missing')}</p>`;
  if (r && !r.dir) {
    const show = d => { if (n !== sideN) return; const pic = thumb(r, sidePx()), shot = ['image', 'video'].includes(r.kind); el.innerHTML = `<div class="stage">${star(r.path)}${pic || (d.text ? `<div class="page">${esc(d.text)}</div>` : ic(FIC[r.kind] || 'file'))}</div><h2>${esc(r.name)}</h2>${dl([['col.type', r.typ], ['col.size', size(r.size)], d.dim && ['dim', d.dim], shot && ['col.shot', d.shot || t('nodate')], shot && ['shotat', placeText(d.place), d.place && `${placeText(d.place)}\n${d.place.lat.toFixed(5)}, ${d.place.lon.toFixed(5)}`], ['col.made', r.made], ['col.mod', r.mod], r.online && ['OneDrive', t('online')], ['col.path', { at: r.at }]])}${tagRow(r.path)}${acts(['open', 'rename1', 'convert', 'trash'])}` };
    if (['image', 'video', 'text'].includes(r.kind)) { const d = await invoke('details', { path: r.path, online: !!r.online, lang: document.documentElement.lang }); show(d) } else show({}); return;
  }
  if (!r && all) return el.innerHTML = `<div class="stage">${ic(VIEWS.find(v => v[0] === S.view)[1])}</div><h2>${T('v.' + S.view)}</h2>${dl([['folders', cnt(all[0])], ['files', cnt(all[1])], ['col.size', size(all[2])]])}<p class="mute" style="font-size:13.5px">${T('pickone')}</p>`;
  if (!r && S.view !== 'files') return el.innerHTML = `<p class="mute" style="font-size:13.5px;margin:0">${T('pickone')}</p>`;
  const p = r ? r.path : S.path, q = S.view === 'files' && S.q, d = !q && S.drives.find(d => same(d.path, p)), x = !q || r ? await invoke('total', { path: p }) : null; if (n !== sideN) return;
  const sys = d?.system, here = r ? null : [S.dirs, S.files, S.size];
  el.innerHTML = `<div class="stage">${ic(q && !r ? 'search' : iconOf(p))}</div><h2>${q && !r ? t('found.t') : esc(nameOf(p))}</h2>${dl([d && d.total && ['usage', `${size(d.total - d.free)} / ${size(d.total)}`], x ? ['folders', cnt(x.dirs)] : here && ['folders', cnt(here[0])], x ? ['files', cnt(x.files)] : here && ['files', cnt(here[1])], x ? ['col.size', size(x.size)] : here && ['col.size', size(here[2])], r && r.made && ['col.made', r.made], r && S.view !== 'files' && parent(p) && ['col.path', { at: parent(p) }]])}${x && S.index ? `<p class="mute" style="margin:0;font-size:13px">${T('subs', { d: S.index.made })}</p>` : ''}${q && !r || !parent(p) ? '' : tagRow(p)}${sys ? `<section class="skip"><h3>${T('skip', 0, 'info')}</h3><p>${T('skip.p')}</p><ul><li>${T('skip.os')}<small>${esc(d.path)}Windows</small></li><li>${T('skip.apps')}<small>${esc(d.path)}Program Files</small></li></ul></section>` : r ? own ? acts() : '' : `<p class="mute" style="font-size:13.5px">${T('pickone')}</p>`}`;
}
/* 경계선: 끌기, 두 번 클릭(기본 너비), 화살표 키 */
for (const [z, pane, key, set, dir] of [['#sizer', '#side', 'sidew', sideW, -1], ['#tsizer', '#tree', 'treew', treeW, 1]].map(([z, ...x]) => [$(z), ...x])) {
  const now = () => $(pane).offsetWidth, done = w => { setCfg(key, w); sidePic() }; let from = null;
  z.onpointerdown = e => { if (e.button) return; e.preventDefault(); z.setPointerCapture(e.pointerId); z.classList.add('on'); from = [e.clientX, now(), 0] };
  z.onpointermove = e => { if (from) from[2] = set(from[1] + dir * (e.clientX - from[0]) / zoom()) };
  z.onpointerup = z.onpointercancel = () => { if (!from) return; z.classList.remove('on'); if (from[2]) done(from[2]); from = null };
  z.ondblclick = () => done(set(DEF[key]));
  z.onkeydown = e => { const d = { ArrowLeft: -16, ArrowRight: 16 }[e.key]; if (d) { e.preventDefault(); e.stopPropagation(); done(set(now() + dir * d)) } };
}
addEventListener('error', e => { const i = e.target; if (i.tagName !== 'IMG') return; const s = i.closest('.th'); if (s) s.outerHTML = ic(i.dataset.k); else i.outerHTML = ic(i.dataset.k) }, true);
function drawStatus() {
  drawDfoot();
  const s = S.scan, l = isList() && S.view !== 'files' ? (S.sel.size ? `<span class="num">${T('selected', { n: num(S.sel.size), s: size([...S.sel.values()].reduce((a, b) => a + b[0], 0)) })}</span>` : '') : S.view === 'files' ? `<span class="num">${T('items', { n: num(S.dirs + S.files) })}</span>${S.sel.size ? `<span class="num">${T('selected', { n: num(S.sel.size), s: size([...S.sel.values()].reduce((a, b) => a + b[0], 0)) })}</span>` : ''}${S.q ? `<span>${T('found')}</span>${textBar()}` : ''}` : '';
  $('#status').innerHTML = l + '<span class="grow"></span>' + lostChip() + jobChip() + (scanning() ? `<span>${t('sc.st')} ${s.phase === 'pause' ? t('paused') : ''}</span><span class="pb${s.phase === 'run' ? ' any' : ''}"><i></i></span><span class="num">${T('sc.n', { n: num(s.files || 0) })}</span><button data-a="scanpause">${T(s.phase === 'pause' ? 'resume' : 'pause')}</button><button data-a="scanshow">${T('sc.more')}</button>` : S.index ? `<span class="num">${T('s.made', { d: S.index.made, n: num(S.index.files) })}</span>` : `<button data-a="scanshow">${T('s.never')}</button>`);
}

/* ---------- 첫 스캔 ---------- */
const scanning = () => ['run', 'pause'].includes(S.scan.phase);
const scanArea = d => T(!driveOn(d) ? 'sc.off' : d.system ? 'sc.own' : 'sc.whole');
const driveOn = d => { const a = cfg('drives')[d.id]; return a ? a === 'on' : d.kind === 'fixed' };
const setDrive = (id, v) => setCfg('drives', { ...cfg('drives'), [id]: v });
const sw = (d, off) => `<button class="sws" role="switch" aria-checked="${driveOn(d)}" aria-label="${esc(t('sc.sw', { n: driveName(d) }))}" data-a="drive" data-v="${esc(d.id)}" ${off ? 'disabled' : ''}><i></i></button>`;
function drawScan() {
  const el = $('#scan'), s = S.scan; el.hidden = !s.on; if (!s.on) return; const list = S.drives.filter(d => d.kind !== 'cd'), y = el.scrollTop, safe = (i, k) => `<p class="safe">${ic(i)}<span>${T(k)}</span></p>`;
  const left = s.phase === 'done' ? `<h1>${T('sc.done')}</h1><div class="big num">${T('sc.n', { n: num(s.files) })}</div>${s.denied ? `<p class="mute">${T('sc.denied', { n: num(s.denied) })}</p>` : ''}${s.saved === false ? `<p class="bad">${T('sc.unsaved')}</p>` : ''}<div class="acts"><button class="btn primary" data-a="scanhide">${T('sc.view')}</button></div>`
    : scanning() ? `<h1>${T('sc.run')}</h1><div class="big num" id="sn"></div><div class="pb${s.phase === 'run' ? ' any' : ''}"><i></i></div><p class="mute cut" id="sc" style="margin:0;font-size:13.5px"></p><div class="acts"><button class="btn primary" data-a="scanhide">${T('sc.bg')}</button><button class="btn" data-a="scanpause">${T(s.phase === 'pause' ? 'resume' : 'pause')}</button><button class="btn quiet" data-a="scanstop">${T('sc.stop')}</button></div><p class="mute" style="font-size:13.5px;margin-top:16px">${T('sc.tray')}</p>`
    : `<h1>${T('sc.t')}</h1><p class="lead">${T('sc.lead')}</p>${safe('lock', 'sc.safe')}${safe('cloud', 'sc.cloud')}<div class="acts"><button class="btn primary" data-a="scanstart" ${list.some(driveOn) ? '' : 'disabled'}>${T('sc.start')}</button><button class="btn quiet" data-a="scanhide">${T('sc.later')}</button></div>`;
  el.innerHTML = `<div class="in"><div>${logo(56)}${left}</div><div>${list.map(d => `<div class="drv"><div class="top">${ic(DIC[d.kind])}<div class="grow"><b>${esc(driveName(d))}</b><div class="sub num">${d.total ? t('sc.used', { u: size(d.total - d.free), t: size(d.total) }) : ''}</div></div><span class="mute sar" style="font-size:13.5px">${scanArea(d)}</span>${sw(d, scanning())}</div>${driveOn(d) && d.system ? `<ul>${S.known.map(([k, p]) => `<li>${T('k.' + k)}<small class="cut">${esc(p)}</small></li>`).join('')}</ul>` : ''}</div>`).join('')}<p class="mute" style="font-size:13px;margin:0">${T('sc.usb')}</p></div></div>`; el.scrollTop = y; scanTick();
}
function scanTick() { const s = S.scan; if ($('#sn')) { $('#sn').textContent = t('sc.n', { n: num(s.files || 0) }); $('#sc').textContent = s.now || '' } const n = $('#status .pb + .num'); if (n) n.textContent = t('sc.n', { n: num(s.files || 0) }) }
async function scanStart() { const ids = S.drives.filter(d => d.kind !== 'cd' && driveOn(d)).map(d => d.id); if (!ids.length || scanning()) return; setCfg('scanned', true); Object.assign(S.scan, { phase: 'run', files: 0, now: '' }); drawScan(); drawStatus(); await invoke('scan_start', { ids }) }
async function onScan(v) {
  const was = S.scan.phase; if (v.phase === 'idle') return; Object.assign(S.scan, v);
  if (v.phase === 'done') { S.index = { files: v.files, made: v.made }; if (!S.scan.on) { toast(`${t('sc.done')}. ${t('sc.n', { n: num(v.files) })}`); S.scan.phase = 'idle' } drawScan(); load(true); return }
  if (v.phase === 'stopped') { S.scan.phase = 'idle'; toast(t('sc.stopped')); drawScan(); drawStatus(); return }
  if (was !== v.phase) { drawScan(); drawStatus() } else scanTick();
}
/* 새 드라이브: 연결되면 한 번 묻고, 답은 드라이브의 고유 번호로 기억합니다 */
async function watchDrives() {
  if (document.hidden) return; const v = await invoke('drives'), sig = l => l.map(d => d.id + d.path + d.label).join(), was = S.drives; S.known = v.known; if (sig(was) === sig(v.drives)) { S.drives = v.drives; return }
  S.drives = v.drives; const add = v.drives.find(d => !d.system && d.kind !== 'cd' && !was.some(x => x.id === d.id) && !cfg('drives')[d.id]);
  if (S.path && !driveOf(S.path)) openDir(home()); drawTree(); drawScan();
  if (add) $('#ask').innerHTML = `<div><b style="font-weight:650">${T('ask.t')}</b><p>${room(w => esc(w('ask.p', { n: driveName(add, w), s: size(add.total - add.free) })))}</p><div class="row">${[['on', 'ask.scan', 'primary'], ['', 'sc.later', ''], ['off', 'ask.never', 'quiet']].map(([v, k, c]) => `<button class="btn sm ${c}" data-a="newdrive" data-v="${v}|${esc(add.id)}">${T(k)}</button>`).join('')}</div></div>`; else if (!v.drives.some(d => $('#ask').innerHTML.includes(esc(d.id)))) $('#ask').innerHTML = '';
}

/* ---------- 폴더 탭: 하나뿐이면 숨기고, 탭마다 폴더·정렬·선택·검색을 따로 기억합니다 ---------- */
const tabPath = i => i === S.tab ? left().path : S.tabs[i].path;
function keepTab() { setPane(0); S.tabs[S.tab] = { path: S.path, back: [...S.back], q: S.q, sort: S.sort, group: S.group, sel: new Map(S.sel), y: $('#flist')?.scrollTop || 0 } }
async function loadTab(i) {
  const x = S.tabs[S.tab = i]; Object.assign(S, { path: x.path, back: x.back || [], q: x.q || '', sort: x.sort || ['name', true], group: !!x.group, view: 'files', cur: -1, anchor: -1 }); S.sel = x.sel || new Map(); clearTimeout(qT); if ($('#q')) $('#q').value = S.q;
  drawFrame(); drawFtabs(); const l = $('#flist'); if (l) { S.count = Math.max(S.count, Math.ceil((x.y || 0) / ROW) + 60); paint(); l.scrollTop = x.y || 0 } await load(true); await unfold(S.path); drawTree(); $('#ftabs [aria-selected=true]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
}
function goTab(i) { if (!S.tabs[i] || i === S.tab) return; keepTab(); return loadTab(i) }
function openTab(p) { keepTab(); S.tabs.push({ path: p, sort: S.sort }); return loadTab(S.tabs.length - 1) }
function closeTab(i) { if (S.tabs.length < 2) return; const at = S.tab; keepTab(); S.tabs.splice(i, 1); if (i !== at) { S.tab = i < at ? at - 1 : at; return drawFtabs() } return loadTab(Math.min(at, S.tabs.length - 1)) }
function moveTab(a, b) { keepTab(); const cur = S.tabs[S.tab], [x] = S.tabs.splice(a, 1); S.tabs.splice(b, 0, x); S.tab = S.tabs.indexOf(cur); drawFtabs() }
function drawFtabs() {
  const el = $('#ftabs'); el.hidden = S.view !== 'files' || S.tabs.length < 2; if (el.hidden) return el.innerHTML = '';
  el.innerHTML = `<div class="ftl" role="tablist">${S.tabs.map((_, i) => { const p = tabPath(i); return `<div class="ft" draggable="true" data-ft="${i}" aria-selected="${i === S.tab}" title="${esc(where(p))}${i < 9 ? ` (Ctrl+${i + 1})` : ''}"><button role="tab" aria-selected="${i === S.tab}" data-a="ftab" data-v="${i}">${ic(iconOf(p))}<span class="cut">${esc(nameOf(p))}</span></button><button class="ftx" data-a="ftclose" data-v="${i}" title="${t('c.closetab')}">${ic('x')}</button></div>` }).join('')}</div><button class="ib" data-a="cmd" data-v="newtab" title="${t('c.newtab')} (Ctrl+T)">${ic('plus')}</button>`;
}

/* ---------- 설정, 정보, 닫기 ---------- */
const seg = (k, l) => `<div class="seg">${l.map(([v, n]) => `<button data-a="set" data-v="${k}|${v}" aria-pressed="${cfg(k) === v}">${n}</button>`).join('')}</div>`;
function dlgSettings() {
  const y = D.open ? D.scrollTop : 0;
  dlg(t('c.settings'), `${NW.v ? `<section>${newsRow()}</section>` : ''}<section><h2 id="langh">${T('s.lang')}</h2><label class="row">${ic('globe')}<select class="inp" id="lang" aria-labelledby="langh" style="width:180px;height:36px">${S.langs.map(([v, n]) => `<option value="${v}" ${document.documentElement.lang === v ? 'selected' : ''}>${esc(n)}</option>`).join('')}</select></label></section><section><h2>${T('mode')}</h2>${seg('mode', ['system', 'light', 'dark'].map(k => [k, T('mode.' + k)]))}</section><section><h2>${T('s.scan')}</h2>${S.drives.filter(d => d.kind !== 'cd').map(d => `<div class="row" style="padding:5px 0">${ic(DIC[d.kind])}<span class="grow">${esc(driveName(d))} <span class="mute" style="font-size:13px">${scanArea(d)}</span></span>${sw(d)}</div>`).join('')}<p class="help">${T('s.scan.p')}</p><div class="row" style="margin-top:10px"><span class="grow mute num" style="font-size:13px">${S.index ? t('s.made', { d: S.index.made, n: num(S.index.files) }) : t('s.never')}</span><button class="btn sm" data-a="rescan" ${scanning() ? 'disabled' : ''}>${T(S.index ? 's.rescan' : 'sc.start')}</button></div></section><section><h2>${T('s.close')}</h2>${seg('close', [['', T('s.close.ask')], ['tray', T('s.close.tray')], ['quit', T('s.close.quit')]])}</section>${moreSet()}${rstSet()}${S.store ? '' : updSet()}`, 'mid');
  D.scrollTop = y; $('#lang').onchange = e => { setCfg('lang', e.target.value); setLang(e.target.value).then(() => { draw(); dlgSettings() }) };
}
const dlgClose = q => q === true ? ask(t('c.exit'), `<p>${T('quit.p', { n: num(busyJobs()) })}</p>`, T('quit.ok'), () => { quit(true) }, 'danger') : dlg(t('cl.t'), `<p>${T(busyJobs() ? 'cl.busy' : 'cl.p')}</p><label class="ck"><input type="checkbox" id="clr">${T('cl.r')}</label><div class="end"><button class="btn primary" data-a="bye" data-v="tray">${T('s.close.tray')}</button><button class="btn" data-a="bye" data-v="quit">${T('s.close.quit')}</button><button class="btn quiet" data-a="dclose">${T('cancel')}</button></div>`);
async function setLang(id) { await useLang(id, S.langs.map(x => x[0])); localStorage.setItem('lang', id); menuSync(); const w = [t('tray.open'), t('c.exit')]; if (String(cfg('tray_text')) !== String(w)) setCfg('tray_text', w); invoke('tray_text', { open: w[0], quit: w[1] }).catch(() => {}) }

/* ---------- 누르기 ---------- */
const A = {
  cmd: v => run(v), sidefav: v => setFav([v], !isFav(v)), sideopen: v => sideWhat().r?.dir ? openDir(v) : openFile(v), go, win: v => WIN[v](), dclose: () => D.close(), toastgo: () => { hideToast(); toastFn?.() },
  dir: v => openDir(v), twist, updir: () => { const p = parent(S.path); if (p && !S.q) openDir(p) }, backdir: () => { const p = S.q ? S.path : S.back.pop(); if (p) openDir(p, false) },
  sort: k => { const [a, b] = sortNow(); setSort(...(a !== k ? [k, true] : b ? [k, false] : ['', true])) }, ckall: selectAll, ck: (_, b) => { const i = +b.closest('tr').dataset.i; pick(i, { ctrlKey: true }) },
  ftab: v => goTab(+v), ftclose: v => closeTab(+v), morebtn: (_, b) => { const r = b.getBoundingClientRect(); popup(M.over, r.left, r.bottom) },
  ribck: v => pinItem(v).run(), ribrm: v => pinItem(v).run(), ribreset: () => { setRibbon(DEFAULT_RIBBON); drawCat($('#fq').value) }, ribmv: v => { const [i, d] = v.split('|').map(Number), a = cfg('ribbon').filter(id => CMD[id]);[a[i], a[i + d]] = [a[i + d], a[i]]; setRibbon(a) },
  scanstart: scanStart, scanshow: () => run('firstscan'), scanhide: () => { S.scan.on = false; if (S.scan.phase === 'done') S.scan.phase = 'idle'; setCfg('scanned', true); drawScan(); drawStatus() }, scanpause: () => { const on = S.scan.phase === 'run'; invoke('scan_pause', { on }); S.scan.phase = on ? 'pause' : 'run'; drawScan(); drawStatus() }, scanstop: () => invoke('scan_stop'),
  rescan: () => { D.close(); S.scan.on = true; scanStart() }, drive: v => { const d = S.drives.find(d => d.id === v); setDrive(v, driveOn(d) ? 'off' : 'on'); D.open ? dlgSettings() : drawScan() }, newdrive: v => { const i = v.indexOf('|'), a = v.slice(0, i), id = v.slice(i + 1); $('#ask').innerHTML = ''; if (a) setDrive(id, a); if (a === 'on') scanStart() },
  set: v => { const [k, x] = v.split('|'); k === 'mode' ? setMode(x) : setCfg(k, x); dlgSettings() },
  bye: async v => { if ($('#clr').checked) { setCfg('close', v); await saveNow() } D.close(); if (v === 'quit') return quit(true); if (saveT) await saveNow(); WIN.destroy() },
};
document.addEventListener('click', e => {
  const b = e.target.closest('[data-a]'); if (b) { if (b.disabled) return; const c = b.dataset.v; return A[b.dataset.a](c, b) }
  const r = e.target.closest('tr.r[data-i]'); if (r) { $('#flist').focus({ preventScroll: true }); return pick(+r.dataset.i, e) } if (e.target.closest('#flist') && S.sel.size) { S.sel.clear(); after() }
});
document.addEventListener('dblclick', e => { const r = e.target.closest('tr.r[data-i]'); if (!r || e.target.closest('input')) return; const x = rowAt(+r.dataset.i); if (x) x.dir ? openDir(x.path) : openFile(x.path) });
const dirMenu = p => [{ w: 'c.open', icon: 'folderopen', run: () => openDir(p) }, { w: 'open.newtab', icon: 'plus', run: () => openTab(p) }, ...(parent(p) ? [{ w: 'open.parent', icon: 'up', run: () => openDir(parent(p)) }] : []), '-', ...['cut', 'copy', '-', 'move', 'copyto', 'rename1', 'trash'].map(i => i === '-' ? i : onlyOn([p], item(i))), '-', ...(parent(p) ? [tagItem([p])] : []), favItem([p]), ...grpItem([p]), onlyOn([p], protItem([p])), multiItem(p), 'zip', ...odItem([p])];
document.addEventListener('contextmenu', e => {
  if (e.target.closest('input:not([type=checkbox]),textarea')) return; e.preventDefault(); const at = [e.clientX, e.clientY], r = e.target.closest('tr.r[data-i]'), n = e.target.closest('#tree .node:not(.tn)'), rb = e.target.closest('.rb[data-v]'), ft = e.target.closest('.ft');
  if (r) { const x = rowAt(+r.dataset.i); if (!x) return; if (!S.sel.has(x.path)) pick(+r.dataset.i, {}); return popup(x.dir && S.sel.size < 2 ? dirMenu(x.path) : ['open', ...(S.q || S.view !== 'files' ? ['reveal'] : []), '-', 'cut', 'copy', '-', 'move', 'copyto', 'dup', 'shortcut', '-', 'rename1', 'rename', tagItem(), favItem(), ...grpItem(), protItem(), '-', 'convert', 'zip', ...(isArc(x.path) ? ['unzip'] : []), ...(isPdf(x.path) ? ['pdfmerge', 'pdfsplit'] : []), '-', ...odItem(), 'inuse', '-', 'trash', 'purge'], ...at) }
  if (n) return popup(dirMenu(n.dataset.d), ...at); if (rb && rb.dataset.v !== 'ribbon') return popup([pinItem(rb.dataset.v), 'ribbon'], ...at);
  if (ft) { const i = +ft.dataset.ft; return popup([{ w: 'c.closetab', icon: 'x', key: 'Ctrl+W', run: () => closeTab(i) }, { w: 'tab.others', run: async () => { await goTab(i); keepTab(); S.tabs = [S.tabs[S.tab]]; S.tab = 0; drawFtabs() } }], ...at) }
  const fg = e.target.closest('tr.fg'); if (fg) return popup(grpMenu(fg.dataset.grp), ...at); if (byGrp() && e.target.closest('#flist') && !e.target.closest('thead')) return popup([{ w: 'fg.newm', icon: 'plus', run: () => newGrp() }, ...(S.marks.groups.length ? ['-', ...foldMenu()] : [])], ...at);
  if (S.view !== 'files') return; if (e.target.closest('#flist')) popup(['refresh', { w: 'sort', icon: 'filter', sub: sortMenu() }, { w: 'groupby', icon: 'group', sub: groupMenu() }, '-', 'newfolder', 'paste', '-', 'all'], ...at);
});
document.addEventListener('mousedown', e => { if (e.button === 1 && e.target.closest('.ft,.node,tr.r')) e.preventDefault(); if (e.shiftKey && e.target.closest('tr.r')) e.preventDefault() });
document.addEventListener('auxclick', e => { if (e.button === 3) return A.backdir(); if (e.button !== 1) return; const f = e.target.closest('.ft'), n = e.target.closest('#tree .node:not(.tn)'), r = e.target.closest('tr.r[data-i]'); if (f) closeTab(+f.dataset.ft); else if (n) openTab(n.dataset.d); else if (r && rowAt(+r.dataset.i)?.dir) openTab(rowAt(+r.dataset.i).path) });
/* 검색: 잠깐 멈추면 찾습니다 */
let qT = 0;
document.addEventListener('input', e => { if (e.target.id !== 'q') return; clearTimeout(qT); qT = setTimeout(() => { const q = $('#q').value.trim(); if (q === S.q) return; S.q = q; load(); drawTree() }, 180) });
addEventListener('keydown', e => {
  const k = e.key, c = e.ctrlKey, code = e.code, inp = e.target.matches('input:not([type=checkbox]),select,textarea'); if (k === 'F11') { e.preventDefault(); return fullscreen() }
  if (M.panels.length) { if (k === 'Escape') { e.preventDefault(); return closeFrom(M.panels.length - 1) } const p = M.panels.at(-1), l = [...p.el.querySelectorAll('button:enabled')], i = l.findIndex(b => b.classList.contains('hi') || b === document.activeElement); const to = n => { l.forEach(b => b.classList.remove('hi')); const b = l[(n + l.length) % l.length]; b.classList.add('hi'); b.focus() };
    if (k === 'ArrowDown') { e.preventDefault(); return to(i + 1) } if (k === 'ArrowUp') { e.preventDefault(); return to(i < 0 ? -1 : i - 1) } if (k === 'ArrowRight' && i >= 0 && p.items[l[i].dataset.i].sub) { e.preventDefault(); over(M.panels.length - 1, l[i]); return M.panels.at(-1).el.querySelector('button')?.focus() } if (k === 'ArrowLeft' && M.panels.length > 1) { e.preventDefault(); const f = p.from; closeFrom(M.panels.length - 1); return f?.focus() } if ((k === 'ArrowLeft' || k === 'ArrowRight') && M.top >= 0) { e.preventDefault(); return openTop((M.top + (k === 'ArrowRight' ? 1 : 6)) % 7, true) } return }
  if (D.open) return; const hit = f => { e.preventDefault(); f() };
  if (c && !e.altKey) { const m = { KeyT: 'newtab', KeyW: 'closetab', KeyA: inp ? '' : 'all', Comma: 'settings', ...(inp || S.scan.on ? {} : { KeyZ: 'undo', KeyY: 'redo', KeyD: 'fav', ...(isList() ? { KeyX: 'cut', KeyC: 'copy' } : {}), ...(S.view === 'files' ? { KeyV: 'paste' } : {}) }) }[code]; if (code === 'KeyR' && e.shiftKey && !inp) return hit(() => run('rename')); if (code === 'KeyN' && e.shiftKey && S.view === 'files') return hit(() => run('newfolder')); if (m && !e.shiftKey) return hit(() => run(m)); if (code === 'KeyF') return hit(() => { if (S.view !== 'files') go('files'); $('#q').focus(); $('#q').select() }); if (code === 'KeyQ') return hit(quit); if (/^[1-9]$/.test(k)) return hit(() => goTab(k - 1)); if (k === '+' || k === '=') return hit(() => setZoom(cfg('zoom') + .1)); if (k === '-') return hit(() => setZoom(cfg('zoom') - .1)); if (k === '0') return hit(() => setZoom(1)) }
  if (k === 'F5' || (c && code === 'KeyR')) return hit(refresh); if (e.altKey && k === 'ArrowLeft') return hit(A.backdir); if (e.altKey && k === 'ArrowUp') return hit(A.updir); if (e.altKey && k !== 'F4' && k.startsWith('Arrow')) return e.preventDefault();
  if (inp) { if (k === 'Escape') { e.target.value = ''; clearTimeout(qT); if (e.target.id === 'mq') { LV.multi.q = ''; load() } if (S.q) { S.q = ''; load() } $('#flist')?.focus() } else if (k === 'ArrowDown' && $('#flist') && e.target.type === 'search') hit(() => { $('#flist').focus(); moveTo(0, {}) }); return }
  if (S.view === 'dupes' && k === 'Delete') return hit(() => run('trash')); if (!isList() || S.scan.on || (e.target.closest('button') && [' ', 'Enter'].includes(k))) return; const page = Math.max(1, Math.floor(($('#flist')?.clientHeight || 400) / ROW) - 2);
  const mv = { ArrowDown: S.cur + 1, ArrowUp: S.cur < 0 ? 0 : S.cur - 1, Home: 0, End: S.count - 1, PageDown: S.cur + page, PageUp: S.cur - page }[k]; if (mv != null) return hit(() => moveTo(mv, e));
  if (k === 'Enter') return hit(openSel); if (k === 'F2') return hit(() => run('rename1')); if (k === 'Delete') return hit(() => run(e.shiftKey ? 'purge' : 'trash')); if (k === 'Backspace') return hit(A.backdir); if (k === 'Escape' && (S.sel.size || S.cut.size)) { S.sel.clear(); S.cut.clear(); after() }
});
/* 끌어서 순서 바꾸기: 리본 버튼, 편집 창, 탭 */
let drag = null; const half = (el, e) => { const r = el.getBoundingClientRect(); return ['LI', 'TR'].includes(el.tagName) ? e.clientY > r.top + r.height / 2 : e.clientX > r.left + r.width / 2 }, unmark = () => $$('.dropL,.dropR,.dropT,.dropB,.dropin,.dropg').forEach(x => x.classList.remove('dropin', 'dropg', 'dropL', 'dropR', 'dropT', 'dropB'));
const over2 = e => { const s = drag?.pin ? '[data-pin]' : drag?.grp ? 'tr.fg' : drag ? '.ft' : '', x = s && e.target.closest?.(s); return x && (drag.pin ? x.dataset.pin !== drag.pin : drag.grp ? x.dataset.grp !== drag.grp : +x.dataset.ft !== drag.tab) ? x : null }, below = (x, e) => !!x.dataset.grp && half(x, e);
addEventListener('dragstart', e => { const p = e.target.closest?.('[data-pin]'), f = e.target.closest?.('.ft'), g = e.target.closest?.('tr.fg'); drag = p ? { pin: p.dataset.pin } : f ? { tab: +f.dataset.ft } : g ? { grp: g.dataset.grp } : dragFiles(e); if (drag) { e.dataTransfer.setData('text/plain', ''); e.dataTransfer.effectAllowed = drag.files ? 'copyMove' : 'move' } else e.preventDefault() });
addEventListener('dragover', e => { unmark(); e.preventDefault(); if (drag?.files) return S.view === 'favs' ? overGrp(e) : overFiles(e); const x = over2(e); if (!x) { e.dataTransfer.dropEffect = 'none'; return } x.classList.add(drag.grp ? (below(x, e) ? 'dropB' : 'dropT') : x.tagName === 'LI' ? (half(x, e) ? 'dropB' : 'dropT') : half(x, e) ? 'dropR' : 'dropL') });
addEventListener('drop', e => { unmark(); e.preventDefault(); if (drag?.files) { const g = S.view === 'favs' ? grpGood(e) : null; if (S.view !== 'favs') dropFiles(e); else if (g != null) setGrp(drag.files, g); drag = null; return } const x = over2(e); if (!x) return; if (drag.grp) { const l = S.marks.groups.map(y => y.name).filter(y => y !== drag.grp); putGrp(drag.grp, l[x.dataset.grp ? l.indexOf(x.dataset.grp) + below(x, e) : l.length]) } else if (drag.pin) { const a = cfg('ribbon').filter(y => y !== drag.pin && CMD[y]); a.splice(a.indexOf(x.dataset.pin) + half(x, e), 0, drag.pin); setRibbon(a) } else { const i = +x.dataset.ft; moveTab(drag.tab, i + half(x, e) - (i > drag.tab)) } drag = null });
addEventListener('dragend', () => { unmark(); drag = null });
/* 왼쪽 아이콘과 리본 아이콘의 이름. 누른 버튼의 이름은 마우스가 벗어날 때까지 다시 표시하지 않습니다(열린 메뉴를 가림). */
for (const id of ['#rail', '#ribbon']) {
  let hush = '';
  $(id).addEventListener('pointerover', e => {
    const b = e.target.closest('[data-tip]'), el = $('#tip'); if (b?.dataset.tip !== hush) hush = ''; el.hidden = !b || !!hush; if (el.hidden) return; el.textContent = b.dataset.tip;
    const z = zoom(), r = b.getBoundingClientRect(), a = $('#app').getBoundingClientRect(), x = (r.left - a.left) / z, y = (r.top - a.top) / z, w = r.width / z, h = r.height / z;
    el.style.left = (id === '#rail' ? x + w + 8 : Math.max(6, Math.min(x + (w - el.offsetWidth) / 2, a.width / z - el.offsetWidth - 6))) + 'px'; el.style.top = (id === '#rail' ? y + (h - el.offsetHeight) / 2 : y + h + 4) + 'px';
  });
  for (const k of ['pointerleave', 'pointerdown']) $(id).addEventListener(k, e => { $('#tip').hidden = true; hush = k === 'pointerdown' ? e.target.closest('[data-tip]')?.dataset.tip || '' : '' });
}

