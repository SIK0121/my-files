'use strict';
/* 새 버전: 리본 아래 알림 줄, 설정 아이콘의 숫자 배지, 지금 업데이트 */
const NW = { v: null, show: false, can: false, step: { phase: '' }, hit: 0 };
const upRuns = () => ['down', 'wait', 'ready', 'go'].includes(NW.step.phase);
/* Microsoft Store 버전은 업데이트를 Store가 하므로 업데이트 확인을 명령과 리본에서 뺍니다 */
const noUpdate = () => { delete CMD.update; for (const c of CATS) c[1] = c[1].filter(k => k !== 'update'); if (cfg('ribbon').includes('update')) setCfg('ribbon', cfg('ribbon').filter(k => k !== 'update')) };
async function newsLook() {
  if (S.store) return;
  const n = await invoke('news_get'); Object.assign(NW, { v: n.v, can: n.can, step: n.step }); if (n.tell) NW.show = true; if (!n.v) NW.show = false;
  if (n.back) toast(t('up.done', { v: S.version })); if (n.back === false) NW.step = { phase: 'fail', why: 'other' }; drawNews();
}
/* 배지는 새 버전이 있는 동안 늘 보입니다. 무시하기를 눌러도 남습니다. */
const gear = () => { const n = NW.v ? t('up.badge', { n: 1 }) : '', w = t('c.settings'); return `<button data-a="cmd" data-v="settings" aria-label="${w}${n && ', ' + n}" data-tip="${w}${n && ', ' + n}">${ic('settings')}${NW.v ? '<i class="bdg num" aria-hidden="true">1</i>' : ''}</button>` };
const upBtn = () => `<button class="btn sm primary" data-a="upgo">${T(NW.can ? 'up.now' : 'up.go')}</button>`, upWhat = () => NW.can ? `<button class="btn sm quiet" data-a="newsgo">${T('up.what')}</button>` : '';
function drawNews() {
  const g = $('#rail [data-v=settings]'); if (g) g.outerHTML = gear(); const e = $('#upd'), p = NW.step.phase, s = NW.step, x = `<button class="ib" data-a="uphide" title="${t('close')}">${ic('x')}</button>`; e.hidden = !p && !NW.show; if (e.hidden) return e.innerHTML = ''; e.classList.toggle('bad', p === 'fail');
  if (p === 'down' && $('#updb')) { $('#updb').style.width = s.all ? Math.min(100, s.done / s.all * 100) + '%' : '0%'; return $('#updn').textContent = s.all ? `${size(s.done)} / ${size(s.all)}` : '' }
  e.innerHTML = ic(p === 'fail' ? 'info' : 'download') + (p === 'down' ? `<b>${T('up.down')}</b><span class="pb"><i id="updb" style="width:0%"></i></span><span class="num mute" id="updn"></span><span class="grow"></span><button class="btn sm" data-a="upstop">${T('cancel')}</button>`
    : p === 'fail' ? `<b>${T('up.bad')}</b><span class="mute grow">${T({ net: 'tool.bad', sign: 'tool.sha', nolog: 'net.nolog' }[s.why] || 'up.badh')}</span><button class="btn sm primary" data-a="upgo">${T('up.again')}</button><button class="btn sm" data-a="newsgo">${T('up.go')}</button>${x}`
      : p ? `<b>${T(p === 'go' ? 'up.set' : 'up.wait')}</b><span class="mute grow">${T('up.waith')}</span>${p === 'go' ? '' : `<button class="btn sm" data-a="upstop">${T('cancel')}</button>`}`
        : `<b>${T('up.new', { v: NW.v })}</b><span class="mute grow">${T('up.mine', { v: S.version })}</span>${upBtn()}<button class="btn sm" data-a="upskip">${T('up.skip')}</button>${upWhat()}${x}`);
}
Object.assign(A, {
  newsgo: async () => { try { await invoke('news_open') } catch { toast(t('up.fail')) } }, uphide: () => { NW.show = false; if (NW.step.phase === 'fail') NW.step = { phase: '' }; drawNews() }, upskip: () => { invoke('news_skip'); NW.show = false; drawNews() },
  upgo: async () => { if (!NW.can) return A.newsgo(); if (D.open) D.close(); try { await invoke('up_start') } catch { onUp({ phase: 'fail', why: 'other' }) } }, upstop: () => invoke('up_stop'),
  updon: async () => { setCfg('upd', !cfg('upd')); await saveNow(); await newsLook(); if (D.open) dlgSettings() },
});
/* 설치하면 Filebrook이 잠깐 닫힙니다. 창이나 메뉴가 열려 있거나 방금까지 무언가 하고 있었으면 기다립니다. */
for (const k of ['keydown', 'pointerdown', 'wheel', 'dragover']) addEventListener(k, () => { NW.hit = performance.now() }, { capture: true, passive: true });
const upFree = () => !D.open && !$('#pop').children.length && $('#scan').hidden && performance.now() - NW.hit > 3000;
async function onUp(s) {
  const was = NW.step.phase; NW.step = s; if (s.phase === 'fail') NW.show = true; if (s.phase !== was || s.phase === 'down') drawNews(); if (D.open && D.querySelector('.uprow') && s.phase !== was) dlgSettings();
  if (s.phase === 'ready' && upFree()) { D.className = 'lock'; D.innerHTML = `<div class="empty"><b>${T('up.set')}</b>${t('up.waith')}</div>`; D.showModal(); if (saveT) await saveNow(); invoke('up_go') } else if (!['ready', 'go'].includes(s.phase) && D.className === 'lock') { D.className = ''; D.close() }
}
D.addEventListener('cancel', e => { if (D.className === 'lock') e.preventDefault() });
/* 설정의 맨 위와 정보에 보이는 줄 */
const newsRow = () => NW.v ? `<div class="sumy row uprow"><span class="grow"><b>${T('up.new', { v: NW.v })}</b><br><span class="mute">${T(upRuns() ? NW.step.phase === 'down' ? 'up.down' : 'up.wait' : 'up.mine', { v: S.version })}</span></span>${upRuns() ? '' : upWhat() + upBtn()}</div>` : '';
const updSet = () => `<section><h2>${T('s.upd')}</h2><div class="row"><span class="grow">${T('s.upd.on')}</span>${sws('updon', '', cfg('upd'), t('s.upd'))}</div><p class="help">${T('s.upd.h')}</p></section>`;
