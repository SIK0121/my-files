'use strict';
/* 드라이브 상태: 드라이브가 스스로 기록한 값(S.M.A.R.T.)으로 정상, 주의, 위험을 나누어 보여 주고, 나빠지면 알립니다. */
const HP = { l: {}, tell: null };
const HIC = { ok: 'checkc', warn: 'warn', bad: 'warn', none: 'info' }, hOf = d => HP.l[d.id] || { level: 'none', why: [] };
const hTag = l => `<span class="hpt" data-h="${l}">${T('hp.' + l, 0, HIC[l])}</span>`;
const hWhy = (h, s = t) => h.level === 'ok' ? s('hp.okp') : h.level === 'none' ? s('hp.nonep') : h.why.map(w => s('hp.w.' + w)).join(' ') + ' ' + s('hp.save');
const hDeg = v => v == null ? '' : `${v}°C`;
/* 드라이브 카드의 맨 아래 줄 */
const hLine = d => { const h = hOf(d), life = h.level === 'none' ? '' : h.life != null ? T('hp.lifen', { p: h.life }) : T('hp.lifeno'), temp = hDeg(h.temp); return `<div class="hpl" title="${esc(hWhy(h))}"><span class="mute">${T('hp.t')}</span>${hTag(h.level)}<span class="grow"></span><span class="mute num lf">${life}</span>${temp && `<span class="mute num">${temp}</span>`}</div>` };
/* 선택한 드라이브의 자세한 값 */
function hBox(d) {
  const h = hOf(d), n = (k, v, hot) => v != null && [T('hp.' + k), v, hot], bad = (k, v) => n(k, v == null ? null : t('count', { n: num(v) }), v);
  const l = [n('temp', h.temp == null ? null : hDeg(h.temp)), n('hours', h.hours == null ? null : t('hp.hoursn', { n: num(h.hours) })), n('life', h.level === 'none' ? null : h.life == null ? t('hp.no') : h.life + '%'), n('spare', h.spare == null ? null : h.spare + '%'), ...['realloc', 'pend', 'lost', 'errors'].map(k => bad(k, h[k]))].filter(Boolean);
  return `<section class="hpb" data-h="${h.level}"><div class="row"><h3>${T('hp.t')}</h3>${hTag(h.level)}<span class="cut grow" title="${esc(hWhy(h))}">${esc(hWhy(h))}</span>${['warn', 'bad'].includes(h.level) ? `<button class="btn sm primary" data-a="hpsave" data-v="${esc(d.path)}">${T('hp.go')}</button>` : ''}</div>${l.length || h.model ? `<dl>${h.model ? `<div class="md"><dt>${T('hp.model')}</dt><dd class="cut" title="${esc(h.model)}">${esc([h.model, h.type].filter(Boolean).join(', '))}</dd></div>` : ''}${l.map(([k, v, hot]) => `<div><dt>${k}</dt><dd class="num${hot ? ' hot' : ''}">${v}</dd></div>`).join('')}</dl>` : ''}</section>`;
}
/* 어느 탭에 있든 리본 아래에 알립니다. */
function drawHp() {
  const e = $('#hpn'), d = HP.tell && S.drives.find(d => d.id === HP.tell); e.hidden = !d; if (!d) return e.innerHTML = ''; const h = hOf(d); e.dataset.h = h.level;
  e.innerHTML = `${ic('warn')}<b>${room(s => esc(s('hp.new', { n: driveName(d, s), s: s('hp.' + h.level) })))}</b><span class="mute grow">${room(s => esc(hWhy(h, s)))}</span><button class="btn sm primary" data-a="hpsave" data-v="${esc(d.path)}">${T('hp.go')}</button><button class="btn sm" data-a="hpsee" data-v="${esc(d.id)}">${T('hp.see')}</button><button class="ib" data-a="hphide" title="${t('close')}">${ic('x')}</button>`;
}
async function hRead() { try { hSet(await invoke('disks')) } catch { HP.l = {} } }
/* 아직 알리지 않은 것 가운데 가장 나쁜 드라이브를 알립니다. */
function hSet(l) { HP.l = l; const n = S.drives.filter(d => l[d.id]?.tell).sort((a, b) => (l[b.id].level === 'bad') - (l[a.id].level === 'bad'))[0]; if (n) { HP.tell = n.id; drawHp() } }
function hTold() { const id = HP.tell; HP.tell = null; drawHp(); if (id && HP.l[id]) { HP.l[id].tell = false; invoke('disk_told', { id, level: HP.l[id].level }) } }
Object.assign(A, { hphide: hTold, hpsee: id => { hTold(); OV.at = id; OV.log = false; go('overview') }, hpsave: p => { hTold(); const c = cfg('cmp') || {}, r = CM.r || c.r || ''; Object.assign(CM, { at: '1', mode: 'backup', l: p, r: driveOf(r) && !same(driveOf(r).path, p) ? r : '' }); go('compare') } });
