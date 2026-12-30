'use strict';
/* 개요의 사용량 기록: 하루에 한 번 남긴 드라이브 사용량을 주기별로 모아 그래프와 표로 보여 줍니다. */
const UL = { rows: null, id: '', unit: 'day', every: 10, span: '30', from: '', to: '' }, DAY = 864e5;
const uD = s => Date.parse(s + 'T00:00:00Z'), uS = n => new Date(n).toISOString().slice(0, 10), uSpan = { day: '30', week: '180', month: '365', year: '', n: '180' };
const uName = (a, b) => a === b ? a : `${a} ~ ${b.slice(a.slice(0, 4) === b.slice(0, 4) ? 5 : 0)}`;
const uMore = v => (v > 0 ? '+' : v < 0 ? '-' : '') + size(Math.abs(v));
/* 보고 있는 기간의 시작 날짜와 종료 날짜 */
function uRange() { const all = UL.rows, a = all[0].at, b = all[all.length - 1].at; if (UL.span === 'x') return [UL.from, UL.to]; const s = UL.span && uS(uD(b) - (UL.span - 1) * DAY); return [s > a ? s : a, b] }
/* 주기마다 마지막 기록 하나를 씁니다. 주는 월요일에 시작하고, 직접 지정한 간격은 마지막 날부터 거꾸로 셉니다. */
function uRows() {
  const all = UL.rows || []; if (!all.length) return []; const [lo, hi] = uRange().map(uD), m = new Map();
  let kinds = null; for (const r of all) { const d = uD(r.at); kinds = r.kinds || kinds; if (d < lo || d > hi) continue; const n = UL.every * DAY, w = (new Date(d).getUTCDay() + 6) % 7;
    const [k, a, b] = UL.unit === 'day' ? [r.at, d, d] : UL.unit === 'week' ? [d - w * DAY, d - w * DAY, d + (6 - w) * DAY] : UL.unit === 'month' ? [r.at.slice(0, 7), 0, 0] : UL.unit === 'year' ? [r.at.slice(0, 4), 0, 0] : (i => [i, hi - (i + 1) * n + DAY, hi - i * n])(Math.floor((hi - d) / n));
    m.set(k, { ...r, kinds, used: r.total - r.free, name: a ? uName(uS(a), uS(Math.min(b, hi))) : k, tick: a ? uS(UL.unit === 'n' ? b : a).slice(5) : k }) }
  return [...m.values()].map((r, i, l) => ({ ...r, more: i ? r.used - l[i - 1].used : null }));
}
const uParts = r => { const l = OK.map(([k, ks]) => [k, ks.reduce((a, y) => a + (r.kinds?.[y]?.[1] || 0), 0)]).filter(p => p[1]), rest = r.used - l.reduce((a, p) => a + p[1], 0); return rest > 0 ? [...l, ['none', rest]] : l };
/* 눈금: 1, 2, 5의 배수로 네다섯 줄 */
function uTicks(lo, hi) { const u = hi >= TB ? TB / 10 : hi >= GB ? GB : MB, raw = (hi - lo) / 4 / u || 1, p = 10 ** Math.floor(Math.log10(raw)), s = [1, 2, 5, 10].find(x => x * p >= raw) * p * u, l = []; for (let v = Math.floor(lo / s) * s; v < hi + s; v += s) l.push(v); return l }
/* 하루의 작은 변화도 보이도록 다른 화면보다 한 자리 더 적습니다. */
const uSize = (v, top = v) => { if (!v) return '0'; const [u, n, k] = top >= TB ? ['TB', TB, 2] : top >= GB ? ['GB', GB, 1] : ['MB', MB, 0]; return (+(v / n).toFixed(k)).toLocaleString(undefined, { minimumFractionDigits: v === top ? k : 0 }) + u };
function uChart(el, l, line) {
  const W = el.clientWidth, H = 230, L = 58, B = 24, T = 14, R = line ? 14 : 4, n = l.length, v = l.map(r => r.used), lo = line ? Math.min(...v) : 0, hi = Math.max(...v), pad = line ? (hi - lo) * .12 || hi * .02 : 0, tk = uTicks(Math.max(0, lo - pad), hi + pad), y0 = tk[0], y1 = tk[tk.length - 1], y = x => T + (H - T - B) * (1 - (x - y0) / (y1 - y0)), step = (W - L - R) / Math.max(1, line ? n - 1 : n), x = i => line ? L + (n > 1 ? i * step : (W - L - R) / 2) : L + (i + .5) * step;
  const every = Math.ceil(n / Math.max(2, Math.floor((W - L) / 74))), grid = tk.map(t => `<line x1="${L}" x2="${W - R}" y1="${y(t)}" y2="${y(t)}"/><text x="${L - 8}" y="${y(t) + 4}" text-anchor="end">${uSize(t, Math.max(y1, t + 1))}</text>`).join('') + l.map((r, i) => (n - 1 - i) % every ? '' : `<text x="${line && i === n - 1 && n > 1 ? W - R : x(i)}" y="${H - 6}" text-anchor="${line && i === n - 1 && n > 1 || x(i) > W - 24 ? 'end' : 'middle'}">${esc(r.tick)}</text>`).join('');
  const bw = Math.min(24, Math.max(1, step - (step > 5 ? 2 : 0))), gap = step > 5 ? 1 : 0;
  const body = line ? `<polyline points="${l.map((r, i) => x(i) + ',' + y(r.used)).join(' ')}"/>${n < 40 ? l.map((r, i) => `<circle class="d" cx="${x(i)}" cy="${y(r.used)}" r="${i === n - 1 ? 4.5 : 3}"/>`).join('') : `<circle class="d" cx="${x(n - 1)}" cy="${y(v[n - 1])}" r="4.5"/>`}` : l.map((r, i) => { let at = 0; const p = uParts(r); return p.map(([k, s], j) => { const a = y(at), b = y(at += s), h = Math.max(0, a - b - (j < p.length - 1 ? gap : 0)); return h < .4 ? '' : `<rect class="ov-${k}" x="${x(i) - bw / 2}" y="${a - h}" width="${bw}" height="${h}"/>` }).join('') }).join('');
  el.innerHTML = `<svg width="${W}" height="${H}" role="img" aria-label="${esc(t(line ? 'ul.trend' : 'ul.kinds'))}"><defs><pattern id="hatch" width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect width="7" height="7" style="fill:var(--k-none);opacity:.55"/><rect width="4" height="7" style="fill:var(--k-none)"/></pattern></defs><g class="grid">${grid}</g>${body}<g class="hov" hidden><line y1="${T}" y2="${H - B}"/>${line ? '<circle r="5"/>' : ''}</g></svg>`;
  const hov = el.querySelector('.hov'), tip = $('#tip');
  el.onpointermove = e => {
    const z = zoom(), b = el.getBoundingClientRect(), px = (e.clientX - b.left) / z, i = Math.max(0, Math.min(n - 1, line ? Math.round((px - L) / step) : Math.floor((px - L) / step))), r = l[n > 1 ? i : 0]; if (!r) return; hov.removeAttribute('hidden'); const c = hov.firstChild; c.setAttribute('x1', x(i)); c.setAttribute('x2', x(i)); if (line) { hov.lastChild.setAttribute('cx', x(i)); hov.lastChild.setAttribute('cy', y(r.used)) }
    tip.dataset.o = 1; tip.hidden = false; tip.classList.add('many'); tip.innerHTML = `<div>${esc(r.name)}</div>` + (line ? [[t('ov.used'), uSize(r.used)], r.more != null && [t('ul.more'), uMore(r.more)], [t('ov.free'), uSize(r.free)]].filter(Boolean).map(([a, c]) => `<div><b>${c}</b> ${a}</div>`).join('') : uParts(r).reverse().map(([k, s]) => `<div><i class="ok-${k}"></i><b>${size(s)}</b> ${esc(oName(k))}</div>`).join(''));
    const a = $('#app').getBoundingClientRect(), w = tip.offsetWidth, h = tip.offsetHeight, X = (e.clientX - a.left) / z; tip.style.left = (X + 14 + w > a.width / z - 8 ? X - w - 14 : X + 14) + 'px'; tip.style.top = Math.max(8, Math.min(a.height / z - h - 8, (e.clientY - a.top) / z - h / 2)) + 'px'; e.stopPropagation();
  };
  el.onpointerleave = () => { hov.setAttribute('hidden', ''); tip.hidden = true; tip.classList.remove('many'); delete tip.dataset.o };
}
/* 지금 추세로 공간이 다 차는 때. 줄고 있거나 5년보다 멀면 보여 주지 않습니다. */
function uFull(l) { const a = l[0], b = l[l.length - 1], days = (uD(b.at) - uD(a.at)) / DAY, per = days ? (b.used - a.used) / days : 0; return { per, days, when: per > 0 && b.free / per < 1826 ? uS(uD(b.at) + b.free / per * DAY).slice(0, 7) : '' } }
async function drawLog(read = true) {
  const d = oNow(); if (read || UL.id !== d?.id) { try { UL.rows = d && await invoke('usage_log', { id: d.id }) || [] } catch { UL.rows = [] } UL.id = d?.id; if (S.view !== 'overview' || !OV.log) return }
  const all = UL.rows, l = uRows(), [from, to] = all.length ? uRange() : [], sel = (id, items, cur) => `<select class="inp" id="${id}">${items.map(([v, n]) => `<option value="${v}" ${v === cur ? 'selected' : ''}>${esc(n)}</option>`).join('')}</select>`, date = (id, v) => `<input class="inp" type="date" id="${id}" value="${v}" min="${all[0]?.at || ''}" max="${all[all.length - 1]?.at || ''}" aria-label="${t('ul.' + id)}">`;
  const bar = `<div class="ulb"><label>${T('ul.drive')}${sel('uld', S.drives.map(x => [x.id, driveName(x)]), d?.id)}</label><div role="group" aria-label="${t('ul.unit')}"><span>${T('ul.unit')}</span><div class="seg">${['day', 'week', 'month', 'year', 'n'].map(k => `<button data-a="ulunit" data-v="${k}" aria-pressed="${UL.unit === k}">${T('ul.u.' + k)}</button>`).join('')}</div></div>${UL.unit === 'n' ? `<label>${T('ul.gap')}<span class="row"><input class="inp" type="number" id="uln" min="2" max="365" value="${UL.every}"><span class="ink">${T('ul.days')}</span></span></label>` : ''}<div role="group" aria-label="${t('ul.span')}"><span>${T('ul.span')}</span><div class="row">${sel('uls', [['30', t('ul.s', { n: 30 })], ['90', t('ul.s', { n: 90 })], ['180', t('ul.s', { n: 180 })], ['365', t('ul.y')], ['', t('ul.all')], ['x', t('ul.x')]], UL.span)}${all.length ? date('ulf', from) + '<span class="ink">~</span>' + date('ult', to) : ''}</div></div><span class="grow"></span><button class="btn sm" data-a="ulsave" ${l.length ? '' : 'disabled'}>${T('ul.save', 0, 'save')}</button></div>`;
  if (l.length < 2) { $('#ov').innerHTML = bar + `<div class="ovd"><div class="empty"><b>${T('ul.none')}</b>${T('ul.nonep')}</div></div>`; return }
  const now = l[l.length - 1], f = uFull(l), diff = now.used - l[0].used, tile = (n, v, h) => `<div class="ot"><span>${n}</span><b class="cut">${v}</b><small class="cut">${h}</small></div>`, ks = OK.map(k => k[0]).filter(k => l.some(r => uParts(r).some(p => p[0] === k))), cols = [...ks, 'none'], cellOf = (r, k) => { const p = uParts(r).find(p => p[0] === k); return p ? size(p[1]) : '' };
  $('#ov').innerHTML = bar + `<div class="ovd"><div class="ots four">${tile(t('ov.used'), uSize(now.used), t('ov.pct', { p: Math.round(now.used / now.total * 100) }))}${tile(t('ul.diff'), uMore(diff), `${l[0].at} ~ ${now.at}`)}${tile(t('ul.per'), uMore(f.per), t('ul.perh', { n: num(f.days) }))}${tile(t('ul.full'), to === all[all.length - 1].at && f.when || t('ul.nofull'), t('ul.fullh'))}</div>
<div class="ulg"><section><h3>${T('ul.trend')}</h3><div class="ulc" id="ulc1"></div></section><section><div class="row"><h3 class="grow">${T('ul.kinds')}</h3></div><div class="ulc" id="ulc2"></div><div class="lgd">${cols.map(k => `<span><i class="sw ok-${k}"></i>${T(oKey(k))}</span>`).join('')}</div></section></div></div>
<div class="ovd ult"><div class="row"><h3 class="grow">${T('ul.list')}</h3><span class="mute num">${T('count', { n: num(l.length) })}</span></div><div class="ulw"><table><thead><tr><th style="width:${['week', 'n'].includes(UL.unit) ? 186 : 116}px">${T('ul.when')}</th><th class="n" style="width:112px">${T('ov.used')}</th><th class="n" style="width:84px">${T('ul.more')}</th><th class="n" style="width:126px">${T('ov.free')}</th>${cols.map(k => `<th class="n">${T(oKey(k))}</th>`).join('')}</tr></thead><tbody>${[...l].reverse().map(r => `<tr><td class="num">${esc(r.name)}</td><td class="n"><b>${uSize(r.used)}</b></td><td class="n">${r.more == null ? '' : r.more ? uMore(r.more) : '0'}</td><td class="n">${uSize(r.free)}</td>${cols.map(k => `<td class="n">${cellOf(r, k)}</td>`).join('')}</tr>`).join('')}</tbody></table></div></div>`;
  const paint = () => { if (!$('#ulc1')) return ro.disconnect(); uChart($('#ulc1'), l, true); uChart($('#ulc2'), l, false) }, ro = new ResizeObserver(() => paint()); ro.observe($('#ulc1'));
}
/* 화면에 보이는 주기와 기간 그대로 저장합니다. 크기는 계산하기 쉽게 GB 단위의 숫자로 적습니다. */
async function uSave(to) {
  const l = uRows(), d = oNow(), g = v => (v / GB).toFixed(3), kinds = OK.map(k => k[0]).concat('none').filter(k => l.some(r => uParts(r).some(p => p[0] === k))), gb = n => `${n} (GB)`;
  const rows = [[t('ul.when'), gb(t('ov.used')), gb(t('ul.more')), gb(t('ov.free')), ...kinds.map(k => gb(oName(k)))], ...l.map(r => { const p = new Map(uParts(r)); return [r.name, g(r.used), r.more == null ? '' : g(r.more), g(r.free), ...kinds.map(k => g(p.get(k) || 0))] })];
  try { const f = await invoke('usage_save', { to, name: `${t('ul.file')} ${d.letter.replace(':', '')} ${l[0].at} ~ ${l[l.length - 1].at}`, rows }); toast(t('ul.saved'), t('bk.show'), async () => { await openDir(parent(f)); select([f]) }) } catch (e) { toast(reason(e)) }
}
Object.assign(A, { ovtab: v => { OV.log = !!v; VIEWF.overview(!v) }, ulunit: v => { UL.unit = v; if (UL.span !== 'x') UL.span = uSpan[v]; drawLog(false) }, ulsave: () => pickDir(t('to.save'), (S.known.find(k => k[0] === 'documents') || [0, home()])[1], uSave) });
$('#main').addEventListener('change', e => {
  const i = e.target.id, v = e.target.value; if (!['uld', 'uls', 'ulf', 'ult', 'uln'].includes(i)) return;
  if (i === 'uld') { OV.at = v; return drawLog() } if (i === 'uls') { if (v === 'x') [UL.from, UL.to] = uRange(); UL.span = v }
  /* 날짜를 바꾸면 그 기간만 봅니다. */
  if (i === 'ulf' || i === 'ult') { if (!v || !e.target.validity.valid) return; const r = uRange(); r[+(i === 'ult')] = v; [UL.from, UL.to] = r.sort(); UL.span = 'x' } if (i === 'uln') UL.every = Math.max(2, Math.min(365, Math.floor(+v) || 10));
  drawLog(false); $('#' + i)?.focus();
});
/* 기록이 없는 날짜를 적으면 원래 날짜로 돌립니다. */
$('#main').addEventListener('focusout', e => { const i = ['ulf', 'ult'].indexOf(e.target.id); if (i >= 0 && UL.rows?.length) e.target.value = uRange()[i] });
