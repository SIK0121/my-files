'use strict';
/* 옮겨진 파일 다시 연결, 사용 중인 파일, 설정과 태그 백업, 새 버전 알림, OneDrive */
const EX = { lost: 0, news: null };

/* ---------- 옮겨진 파일 다시 연결 ---------- */
async function lostLook() { try { const r = await invoke('lost'); EX.lost = r.lost.length; drawStatus(); return r } catch { return { lost: [], found: [] } } }
const lostChip = () => EX.lost ? `<button data-a="cmd" data-v="relink">${T('rl.chip', { n: num(EX.lost) })}</button>` : '';
const dirOr = p => where(parent(p) || p);
async function dlgRelink() {
  dlg(t('c.relink').replace(/\.{3}$/, ''), `<p class="mute">${T('rl.busy')}</p>`, true); const { lost: l, found } = await lostLook(); if (!D.open) return;
  form(t('c.relink').replace(/\.{3}$/, ''), { how: l.map(() => 'no'), to: l.map(() => '') }, s => {
    const n = l.filter((_, i) => s.how[i] !== 'no' && (s.how[i] !== 'pick' || s.to[i])).length;
    return { ok: n ? T('rl.ok', { n: num(n) }) : T('rl.okn'), off: !n, form: `<p class="mute">${T('rl.p')}</p><h2>${T('rl.lost', { n: num(l.length) })}</h2>${l.slice(0, 200).map((x, i) => `<div class="lost"><div class="row">${ic(FIC[x.kind] || 'file')}<div class="grow cut"><b title="${esc(x.path)}">${esc(x.name)}</b><small class="cut">${esc(t('rl.from', { p: dirOr(x.path) }))}</small></div><span class="mute cut" style="font-size:13px;max-width:45%">${esc([x.fav && t('rl.fav'), x.tags.length && t('rl.tag', { n: x.tags.join(', ') }), x.prot && t('rl.prot'), x.snap && t('rl.snap')].filter(Boolean).join(', '))}</span></div>${fSel('how.' + i, [['no', t('rl.no')], ...(x.hit ? [['hit', t(x.sure ? 'rl.sure' : 'rl.maybe', { n: base(x.hit), p: dirOr(x.hit) })]] : []), ...(x.bin ? [['back', t('rl.back')]] : []), ['pick', t('rl.pick')], ['drop', t('rl.drop')]], s.how[i], `aria-label="${esc(t('rl.do', { n: x.name }))}"`)}${s.how[i] === 'pick' ? `<button class="btn sm" style="margin-top:8px;max-width:100%" data-a="rlpick" data-v="${i}">${ic('folderopen')}<span class="cut">${s.to[i] ? esc(where(s.to[i])) : t('rl.pickt')}</span></button>` : ''}</div>`).join('') || `<p class="mute">${T('rl.none')}</p>`}${found.length ? `<h2 style="margin-top:14px">${T('rl.found', { n: found.length })}</h2><div class="plist">${found.map(x => `<div>${ic('check')}<span class="grow cut" title="${esc(x.to)}">${esc(base(x.to))}<small class="cut">${esc(dirOr(x.from))} → ${esc(dirOr(x.to))}</small></span><span class="mute num">${x.at}</span></div>`).join('')}</div>` : ''}<p class="help">${T('rl.usb')}</p>` };
  }, async s => {
    const items = l.map((x, i) => ({ hit: { path: x.path, how: 'link', to: x.hit }, back: { path: x.path, how: 'back', to: x.bin }, pick: s.to[i] && { path: x.path, how: 'link', to: s.to[i] }, drop: { path: x.path, how: 'drop' } })[s.how[i]]).filter(Boolean);
    try { const n = await invoke('relink', { items }); toast(t('rl.done', { n: num(n) }), items.every(x => x.how === 'back') ? '' : t('c.undo'), () => backBefore()); relook() } catch (e) { toast(reason(e)) }
  }, {}, true);
}
A.rlpick = i => { const f = FM; pickFiles(t('rl.pickt'), S.path || home(), '', l => { if (l.length) f.s.to[i] = l[0] }, () => { FM = f; formDraw(true) }) };
const relook = () => { if (isList()) load(true); else VIEWF[S.view]?.(); lostLook() };
async function backBefore(msg) { try { await invoke('before'); if (msg) { note(msg); return location.reload() } relook() } catch (e) { toast(reason(e)) } }

/* ---------- 사용 중인 파일 ---------- */
let UP = [];
async function dlgInuse(paths) {
  UP = Array.isArray(paths) ? paths : isList() || only ? targets() : []; const head = h => dlg(t('c.inuse').replace(/\.{3}$/, ''), `<p class="mute">${T('iu.p')}</p>${h}`, true); head(`<p>${T('rl.busy')}</p>`); let r; try { r = await invoke('using', { paths: UP }) } catch (e) { return head(`<p class="bad">${esc(reason(e))}</p>`) } if (!D.open) return;
  const row = o => `<div>${ic(FIC[o.kind] || 'file')}<span class="grow cut" title="${esc(o.path)}">${esc(base(o.path))}<small class="cut">${T('iu.by', { a: esc(o.app) })}</small></span><button class="btn sm" data-a="iudo" data-v="0|${o.pid}|${esc(o.path)}">${T('iu.show')}</button><button class="btn sm" data-a="iudo" data-v="1|${o.pid}|${esc(o.path)}">${T('iu.close')}</button></div>`, free = r.n - new Set(r.mine.map(x => x.path)).size;
  EX.use = [...r.mine, ...r.rest]; head(`${r.n ? `<h2>${T('iu.sel', { n: num(r.n) })}</h2><div class="plist">${r.mine.map(row).join('')}${free ? `<div>${ic('check')}<span class="grow">${T('iu.free', { n: num(free) })}</span></div>` : ''}</div>` : ''}<h2>${T(r.n ? 'iu.rest2' : 'iu.rest', { n: num(r.rest.length) })}</h2><div class="plist">${r.rest.map(row).join('') || `<div class="mute">${T('iu.none')}</div>`}</div><p class="help">${T('iu.h')}</p><div class="end"><button class="btn" data-a="iuref">${T('c.refresh', 0, 'refresh')}</button><span class="grow"></span><button class="btn primary" data-a="dclose">${T('close')}</button></div>`);
}
Object.assign(A, { iuref: () => dlgInuse(UP), iudo: async v => { const [c, pid, ...p] = v.split('|'), path = p.join('|'); try { await invoke('use_ask', { pid: +pid, path, close: c === '1' }); if (c === '1') { toast(t('iu.asked', { a: EX.use.find(x => x.pid === +pid)?.app || '' })); setTimeout(() => D.open && $('[data-a=iuref]') && dlgInuse(UP), 1500) } } catch (e) { toast(reason(e)) } }, iuwho: v => { const j = S.jobs.find(x => x.id === +v); if (j) dlgInuse(j.fails.filter(f => f.why.startsWith('inuse')).map(f => f.path)) } });

/* ---------- 설정과 태그 백업 ---------- */
const BK = ['set', 'tag', 'fav', 'prot', 'snap', 'auto', 'bundle'], bkN = () => ({ tag: S.marks.names.length, fav: S.marks.favs.length, prot: S.prot.length, snap: SN.saved.length, auto: AU.rules.length + AU.plans.length, bundle: AU.bundles.length });
async function dlgBackup() {
  SN.saved = await invoke('snaps'); const n = bkN(), c = cfg('autobk'); form(t('c.backup').replace(/\.{3}$/, ''), { on: Object.fromEntries(BK.map(k => [k, !c.parts || c.parts.includes(k)])), to: cfg('bkto') || (S.known.find(k => k[0] === 'documents') || [0, home()])[1], every: c.every || 'week' }, s => ({ ok: T('bk.ok'), off: !Object.values(s.on).some(Boolean) || !s.to, form: `<p class="mute">${T('bk.p')}</p><h2>${T('bk.what')}</h2><div class="cks">${BK.map(k => fCk('on.' + k, s.on[k], room(s => s('bk.' + k) + (n[k] != null ? ` (${num(n[k])})` : '')))).join('')}</div><div class="row fld" style="margin-top:12px">${fDir0('to', s.to, 'bk.to')}<label>${T('bk.every')}${fSel('every', ['off', 'day', 'week', 'month'].map(k => [k, t('bk.' + k)]), s.every)}</label></div>`, out: `<div class="sumy"><b>${t('bk.name')} ${ymd(new Date())}.mfbackup</b><span>${room(w => esc(w('bk.in', { p: where(s.to, w) })))}</span></div><p class="help">${T('bk.h')}</p>` }),
    async s => { const parts = BK.filter(k => s.on[k]); try { await saveNow(); const f = await invoke('backup_make', { to: s.to, name: `${t('bk.name')} ${ymd(new Date())}`, parts }); setCfg('bkto', s.to); setCfg('autobk', { every: s.every, to: s.to, name: t('bk.auton'), parts }); toast(t('bk.done', { n: base(f) }), t('bk.show'), async () => { await openDir(parent(f)); select([f]) }) } catch (e) { toast(reason(e)) } });
}
/* 창을 새로 읽어도 남는 알림 */
const note = (k, undo) => sessionStorage.setItem('note', JSON.stringify([k, undo ? 1 : 0]));
async function dlgRestore() {
  const l = await invoke('backup_list'); form(t('c.restore').replace(/\.{3}$/, ''), { id: '0', how: 'merge', l }, s => {
    const b = s.l[+s.id]; return { ok: T('bk.go'), off: !b, form: `<h2>${T('bk.file')}</h2><div class="pickl">${s.l.map((x, i) => `<label><input type="radio" name="bk" data-f="id" value="${i}" ${String(i) === s.id ? 'checked' : ''}>${ic('save')}<span class="grow cut" title="${esc(x.path)}">${esc(base(x.path))}</span><span class="mute num">${x.at}${x.mine ? '' : ', ' + esc(x.pc)}</span></label>`).join('') || `<p class="mute" style="padding:10px 14px;margin:0">${T('bk.none')}</p>`}</div><div class="row" style="margin:-4px 0 14px"><span class="mute grow" style="font-size:13px">${T('bk.else')}</span><button class="btn sm" data-a="bkfind">${T('sn.browse', 0, 'folderopen')}</button></div><div class="fld">${t('bk.how')}${fSeg('how', [['merge', T('bk.merge')], ['over', T('bk.over')]], s.how)}</div>`, out: b ? `<div class="sumy"><b>${T('bk.has')}</b><span>${esc(BK.filter(k => k in b.n).map(k => t('bk.' + k) + (k === 'set' ? '' : ' ' + num(b.n[k]))).join(', '))}</span></div><p class="help">${room(w => w(s.how === 'over' ? 'bk.overh' : 'bk.mergeh') + ' ' + w('bk.find'))}</p>` : '' };
  }, async s => { try { await saveNow(); await invoke('backup_take', { path: s.l[+s.id].path, over: s.how === 'over', name: `${t('bk.before')} ${ymd(new Date())}` }); note('bk.taken', true); location.reload() } catch (e) { toast(reason(e)) } });
}
A.bkfind = () => { const f = FM; pickFiles(t('bk.pick'), cfg('bkto') || here(), '', async l => { let bad = ''; for (const p of l) try { const h = await invoke('backup_look', { path: p }); f.s.l = [h, ...f.s.l.filter(x => !same(x.path, h.path))]; f.s.id = '0' } catch (e) { bad = reason(e) } if (FM === f) formDraw(true); if (bad) toast(bad) }, () => { FM = f; formDraw(true) }) };

/* ---------- OneDrive ---------- */
const odItem = (l = targets()) => l.length && l.every(cloudy) ? [{ label: 'OneDrive', icon: 'cloud', sub: [{ w: 'od.keep', check: l.every(p => S.rows.find(r => r.path === p)?.pin), run: () => odSet(l, true) }, { w: 'od.free', run: () => odSet(l, false) }] }] : [];
async function odSet(l, keep) { try { const n = await invoke('cloud_set', { paths: l, keep }); toast(t(keep ? 'od.kept' : 'od.freed', { n: num(n) })); if (isList()) load(true) } catch (e) { toast(reason(e)) } }

Object.assign(DEF, { upd: true, autobk: {}, bkto: '' });
async function startExtra() {
  await listen('news', newsLook); await listen('up', e => onUp(e.payload)); await listen('prot', e => { S.prot = e.payload; if (isList()) { paint(); drawTree() } }); const m = JSON.parse(sessionStorage.getItem('note') || 'null'); sessionStorage.removeItem('note'); if (m) toast(t(m[0]), m[1] ? t('c.undo') : '', () => backBefore('bk.undone')); newsLook(); lostLook();
}
