'use strict';
/* ---------- 펼침 메뉴: 한 번 누르면 이후에는 올리기만 해도 펼쳐집니다 ---------- */
const M = { panels: [], top: -1, pts: [], timer: 0 };
const zoom = () => +$('#app').style.zoom || 1;
function closeFrom(n) { while (M.panels.length > n) { const p = M.panels.pop(); p.el.remove(); p.from?.classList.remove('hi') } if (!n) { M.top = -1; $$('#menubar button').forEach(b => b.setAttribute('aria-expanded', false)) } }
const norm = it => typeof it === 'string' && it !== '-' ? CMD[it] : it;
function panel(items, r, side, from) {
  const el = document.createElement('div'); el.className = 'menu'; el.setAttribute('role', 'menu'); items = items.map(norm);
  el.innerHTML = items.map((it, i) => it === '-' ? '<hr>' : `<button role="${it.check != null ? 'menuitemcheckbox' : 'menuitem'}" ${it.check != null ? `aria-checked="${it.check}"` : ''} ${it.sub ? 'aria-haspopup="true"' : ''} data-i="${i}" tabindex="-1" ${it.off ? 'disabled' : ''}>${it.check ? ic('check') : it.icon ? ic(it.icon) : '<i></i>'}<span>${it.w ? T(it.w) : esc(it.label)}</span>${it.sub ? ic('chev') : `<kbd>${it.key || ''}</kbd>`}</button>`).join('');
  $('#pop').append(el);
  const z = zoom(), A = $('#app').getBoundingClientRect(), w = el.offsetWidth, h = el.offsetHeight, W = A.width / z, H = A.height / z;
  const L = (r.left - A.left) / z, R = (r.right - A.left) / z, Tp = (r.top - A.top) / z, B = (r.bottom - A.top) / z;
  let x = side ? R + 2 : L, y = side ? Tp - 6 : B + 2, flip = false;
  if (x + w > W - 4) { x = side ? L - w - 2 : W - w - 4; flip = side }
  if (y + h > H - 6) y = Math.max(6, H - h - 6);
  el.style.left = Math.max(4, x) + 'px'; el.style.top = y + 'px';
  const lv = M.panels.length; from?.classList.add('hi'); M.panels.push({ el, items, from, side, flip });
  el.onpointermove = e => { const b = e.target.closest('button'); if (b) hover(() => over(lv, b), b) };
  el.onclick = e => { const b = e.target.closest('button'); if (!b) return; const it = items[b.dataset.i]; if (it.sub) return over(lv, b); closeFrom(0); it.run() };
  el.oncontextmenu = e => { e.preventDefault(); const b = e.target.closest('button'), it = b && items[b.dataset.i]; if (!it?.id) return; closeFrom(0); popup([pinItem(it.id), 'ribbon'], e.clientX, e.clientY) };
}
function over(lv, b) {
  const p = M.panels[lv]; if (!p || !b.isConnected) return; const nx = M.panels[lv + 1];
  p.el.querySelectorAll('.hi').forEach(x => x !== b && x.classList.remove('hi')); b.classList.add('hi');
  if (nx?.from === b) return; closeFrom(lv + 1); b.classList.add('hi');
  const it = p.items[b.dataset.i]; if (it.sub) panel(it.sub, b.getBoundingClientRect(), true, b);
}
/* 펼쳐진 하위 메뉴 쪽으로 비스듬히 움직이는 동안에는 바꾸지 않습니다 */
function aiming() {
  const p = M.panels[M.panels.length - 1]; if (!p || M.pts.length < 2) return false;
  const r = p.el.getBoundingClientRect(), a = M.pts[0], c = M.pts[M.pts.length - 1]; if (a.x === c.x && a.y === c.y) return false;
  const e = p.side ? [p.flip ? r.right : r.left, r.top - 12, p.flip ? r.right : r.left, r.bottom + 12] : [r.left - 12, r.top, r.right + 12, r.top];
  const s = (x1, y1, x2, y2) => (c.x - x2) * (y1 - y2) - (x1 - x2) * (c.y - y2);
  const d = [s(a.x, a.y, e[0], e[1]), s(e[0], e[1], e[2], e[3]), s(e[2], e[3], a.x, a.y)];
  return !(d.some(v => v < 0) && d.some(v => v > 0));
}
let hoverEl = null;
function hover(fn, el) {
  const pl = M.panels[M.panels.length - 1]; if (hoverEl === el && M.timer) return; clearTimeout(M.timer); M.timer = 0; hoverEl = el;
  if (!pl || pl.from === el || !aiming()) return fn();
  M.timer = setTimeout(() => { M.timer = 0; if (hoverEl === el && el.matches(':hover')) fn() }, 260);
}
addEventListener('pointermove', e => { M.pts.push({ x: e.clientX, y: e.clientY }); if (M.pts.length > 5) M.pts.shift(); if (!e.target.closest?.('.menu,#menubar')) { clearTimeout(M.timer); M.timer = 0 } }, true);
function openTop(i, focus) { closeFrom(0); const b = $$('#menubar button')[i]; M.top = i; b.setAttribute('aria-expanded', true); panel(MENUS()[i][1], b.getBoundingClientRect(), false, null); if (focus) M.panels[0].el.querySelector('button:enabled').focus() }
function popup(items, x, y) { closeFrom(0); hideToast(); panel(items, { left: x, right: x, top: y, bottom: y }, false, null) }
const drawMenubar = () => { const l = MENUS(), all = l.map(m => s => s(m[0])); $('#menubar').innerHTML = l.map((m, i) => `<button role="menuitem" aria-haspopup="true" aria-expanded="false" data-m="${i}">${m[0] ? t(m[0]) : ''}</button>`).join('') };
$('#menubar').onclick = e => { const b = e.target.closest('button'); if (b) +b.dataset.m === M.top ? closeFrom(0) : openTop(+b.dataset.m, e.detail === 0) };
$('#menubar').onpointermove = e => { const b = e.target.closest('button'); if (b && M.top >= 0 && +b.dataset.m !== M.top) hover(() => M.top >= 0 && openTop(+b.dataset.m), b) };
addEventListener('pointerdown', e => { if (M.panels.length && !e.target.closest('.menu,#menubar')) closeFrom(0) }, true);
addEventListener('blur', () => closeFrom(0));

