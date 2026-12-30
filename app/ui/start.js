'use strict';
/* ---------- 시작 ---------- */
function fit() { const w = innerWidth, was = S.narrow.join(), z = cfg('zoom') * Math.max(.72, Math.min(1, w / 900)); S.narrow = [w / z < 960, w / z < 1120]; $('#app').style.zoom = z === 1 ? '' : z; WIN.isMaximized().then(m => document.documentElement.toggleAttribute('data-max', m)); if (was !== S.narrow.join()) draw(); else { drawRibbon(); scrolled(); treeW() } }
const home = () => (S.known.find(k => k[0] === 'pictures') || S.known[0] || [0, (S.drives.find(d => d.system) || S.drives[0]).path])[1];
(async () => {
  const b = await invoke('boot'); Object.assign(S, { drives: b.drives, known: b.known, cloud: b.cloud, langs: b.langs, version: b.version, store: !!b.store, set: b.settings }); if (S.store) noUpdate(); applyMode(); localStorage.setItem('mode', cfg('mode'));
  const sys = b.system.slice(0, 2), has = l => S.langs.some(x => x[0] === l); await setLang(has(cfg('lang')) ? cfg('lang') : has(sys) ? sys : has('en') ? 'en' : 'ko');
  await listen('scan', e => onScan(e.payload)); await listen('ask-close', () => dlgClose()); await listen('jobs', e => onJobs(e.payload)); await listen('job-done', e => onDone(e.payload)); await listen('text', e => onText(e.payload)); await listen('tool', e => onTool(e.payload)); await listen('cmp', e => onCmp(e.payload)); await listen('dupes', e => onDupes(e.payload)); await listen('disks', e => { hSet(e.payload); if (S.view === 'overview') VIEWF.overview(false) }); await listen('marks', e => { setMarks(e.payload); if (isList()) paint(); drawSide() }); S.prot = b.prot; setMarks(b.marks); for (const p of cfg('multi') || []) LV.multi.at.set(low(p), p); S.jobs = b.jobs; if (b.scan.phase !== 'idle') Object.assign(S.scan, b.scan);
  const last = cfg('last'), p = last && driveOf(last) ? last : home(); const d = driveOf(p); if (d) S.open.set(low(d.path), d.path); S.path = p; if (d) await readKids(d.path);
  if (!cfg('scanned') && !scanning()) S.scan.on = true;
  // 창 크기를 되돌리는 일은 화면을 읽는 도중에도 일어나므로, 준비가 끝난 여기서부터 듣습니다.
  fit(); addEventListener('resize', () => { closeFrom(0); fit() }); draw(); await openDirFirst(); S.index = await invoke('load_index'); await load(true); await startAuto(); await startExtra(); hRead(); setInterval(watchDrives, 4000); if (b.cut) toast(t('t.cut', { n: num(b.cut) }), t('v.logs'), () => go('logs'));
})();
async function openDirFirst() { const on = S.scan.on; await load(); if (S.err === 'missing') { S.path = home(); await load() } await unfold(S.path); drawTree(); S.scan.on = on; drawScan() }
/* 다른 프로그램에서 파일을 바꾸고 돌아오면 목록을 다시 읽습니다 */
let awayAt = 0; addEventListener('blur', () => awayAt = Date.now()); addEventListener('focus', () => { if (awayAt && Date.now() - awayAt > 1000 && !D.open && !scrolled.busy) refresh(); awayAt = 0 });
