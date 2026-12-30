'use strict';
/* ---------- 초기화: 설정에서 여는 하부 창 ---------- */
const rstSet = () => `<section><h2>${T('rs')}</h2><div class="row"><span class="grow">${T('rs.row')}</span><button class="btn sm" data-a="rstopen">${T('rs.open')}</button></div></section>`;
/* 열려 있는 창 위에 겹쳐 여는 창입니다. 닫으면 없어집니다. */
function subDlg(title, html, cls = '') {
  const el = document.createElement('dialog'), bye = () => el.close(); el.className = 'sub ' + cls; el.innerHTML = `<header><h1>${title}</h1><button class="btn quiet sm" data-x>${T('close')}</button></header>${html}`;
  $('#app').append(el); el.onclose = () => el.remove(); el.onclick = e => { if (e.target.closest('[data-x]')) bye() };
  el.onpointerdown = e => { const r = el.getBoundingClientRect(); if (e.target === el && (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom)) bye() }; el.showModal(); return el;
}
/* 항목마다 [개수(0이면 버튼을 끕니다), 할 일]. 할 일이 실패하면 false를 돌려줍니다. */
const RSN = { snap: 0, log: 0 }, rstTry = async fn => { try { await fn() } catch (e) { toast(reason(e)); return false } };
const RST = {
  area: [() => 1, () => { for (const k of ['treew', 'sidew', 'tree', 'side']) delete S.set[k]; return saveNow() }],
  tag: [() => S.marks.names.length, () => marked('tag_set', { paths: [], on: [], off: [], names: [] })],
  prot: [() => S.prot.length, () => rstTry(async () => { S.prot = await invoke('prot_set', { add: [], remove: S.prot }) })],
  fav: [() => S.marks.favs.length + S.marks.groups.length, async () => await marked('fav_set', { paths: S.marks.favs, on: false }) && marked('fav_groups', { groups: [] })],
  snap: [() => RSN.snap, () => rstTry(async () => { for (const x of await invoke('snaps')) SN.saved = await invoke('snap_do', { what: 'del', id: x.id, name: '', items: [] }) })],
  plan: [() => AU.plans.length + AU.rules.length + AU.bundles.length, () => rstTry(async () => {
    setRibbon(cfg('ribbon').filter(i => !AU.bundles.some(b => i === 'm' + b.id))); for (const [w, l] of [['plan', AU.plans], ['rule', AU.rules], ['bundle', AU.bundles]]) for (const x of [...l]) setAuto(await invoke('auto_do', { what: w + '-del', id: x.id }));
  })],
  log: [() => RSN.log, () => rstTry(() => invoke('logs_clear'))],
  all: [() => 1, async () => {
    await rstCount();
    for (const k in RST) if (!['area', 'all'].includes(k) && RST[k][0]() && await RST[k][1]() === false) return false;
    /* 첫 스캔을 마쳤는지와 마지막으로 연 폴더는 설정이 아니므로 남깁니다. */
    S.set = Object.fromEntries(['scanned', 'last'].filter(k => k in S.set).map(k => [k, S.set[k]])); LV.multi.at.clear(); Object.assign(CM, { l: '', r: '', mode: 'backup', rows: null }); S.kids = {}; localStorage.setItem('mode', 'system'); applyMode();
    const sys = (await invoke('boot')).system.slice(0, 2); await setLang(S.langs.some(x => x[0] === sys) ? sys : 'en'); if (AU.boot[0]) await setBoot(false, false); await hotSync(); for (const p of [...S.open.values()]) await readKids(p); return saveNow();
  }],
};
const rstCount = async () => { const [a, b] = await Promise.all([invoke('snaps'), invoke('logs')]); RSN.snap = a.length; RSN.log = b.length };
function rstBody(el) {
  el.querySelector('.rst').innerHTML = Object.keys(RST).map(k => `<div class="row"><div class="grow"><b>${T('rs.' + k)}</b><p class="help">${T(`rs.${k}.h`)}</p></div><button class="btn sm" data-rst="${k}" ${RST[k][0]() ? '' : 'disabled'}>${T('rs')}</button></div>`).join('');
}
A.rstopen = async () => {
  await rstCount(); const el = subDlg(t('rs'), '<div class="rst"></div>'); rstBody(el);
  el.addEventListener('click', e => { const k = e.target.closest('[data-rst]')?.dataset.rst; if (k) rstAsk(el, k) });
};
function rstAsk(up, k) {
  if (['log', 'all'].includes(k) && S.jobs.some(isLive)) return toast(t('rs.busy'));
  const w = subDlg(t('rs.' + k), `<div class="odw">${ic('warn')}<div><b>${T(`rs.${k}.w`, { n: num(RST[k][0]()) })}</b><p>${T(k === 'area' ? 'rs.sure' : k === 'log' ? 'rs.nolog' : 'rs.undo')}</p></div></div><div class="end"><span class="grow"></span><button class="btn" data-x autofocus>${T('cancel')}</button><button class="btn danger" data-ok>${T('rs')}</button></div>`, 'warn');
  w.querySelector('[data-ok]').onclick = async e => {
    e.target.closest('button').disabled = true; const ok = await RST[k][1]() !== false; await rstCount(); w.close();
    fit(); isList() ? load(true) : 0; draw(); dlgSettings(); if (k === 'all') { up.close(); A.rstopen() } else rstBody(up); if (ok) toast(t('rs.done', { n: t('rs.' + k) }));
  };
}
