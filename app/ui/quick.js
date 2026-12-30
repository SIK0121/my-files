'use strict';
/* 빠른 검색 창: 다른 프로그램을 쓰는 중에도 단축키로 뜨는 작은 창 */
const FQ = { image: 'image', video: 'video', music: 'music', zip: 'zip', app: 'app', folder: 'folder', pdf: 'pdf', sheet: 'sheet', doc: 'doc', text: 'doc' }; let L = [], I = 0, N = 0, wait = 0;
const mark = (n, q) => { const i = low(n).indexOf(low(q)); return q && i >= 0 && low(n).length === n.length ? esc(n.slice(0, i)) + `<mark>${esc(n.slice(i, i + q.length))}</mark>` + esc(n.slice(i + q.length)) : esc(n) };
function draw(msg) { const q = $('#qq').value.trim(); I = Math.max(0, Math.min(I, L.length - 1)); $('#qqr').innerHTML = L.length ? L.map((x, i) => `<button class="qr" data-i="${i}" ${i === I ? 'aria-current="true"' : ''}>${ic(FQ[x.kind] || 'file')}<span class="grow cut">${mark(x.name, q)}<small class="cut">${esc(parent(x.path) || '')}</small></span></button>`).join('') : `<p class="mute">${t(msg || (q ? 'qk.none' : 'qk.type'))}</p>` }
async function find() { const my = ++N, r = await invoke('quick', { q: $('#qq').value }); if (my !== N || !r) return; L = r.rows; I = 0; draw(r.noindex ? 'qk.noindex' : '') }
async function open(i, reveal) { const x = L[i]; if (!x) return; try { await invoke('quick_go', { path: x.path, dir: x.dir, reveal }) } catch (e) { const k = 'w.' + String(e).split(' ')[0]; toast(t(KO[k] ? k : 'w.other')) } }
(async () => {
  const id = localStorage.getItem('lang') || navigator.language.slice(0, 2); await useLang(['ko', 'en', 'ja', 'th', 'es', 'id'].includes(id) ? id : localStorage.getItem('lang') || 'en'); $('.find').insertAdjacentHTML('afterbegin', ic('search')); const q = $('#qq'); q.placeholder = t('qk.ph'); q.setAttribute('aria-label', t('c.quick.s')); $('#qh').textContent = t('qk.h'); draw(); q.focus(); if (q.value) find();
  q.oninput = () => { clearTimeout(wait); wait = setTimeout(find, 90) };
  addEventListener('keydown', e => { if (e.isComposing) return; if (e.key === 'Escape') { e.preventDefault(); WIN.close() } if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); I += e.key === 'ArrowDown' ? 1 : -1; draw() } if (e.key === 'Enter') { e.preventDefault(); open(I, e.ctrlKey) } });
  $('#qqr').onclick = e => { const b = e.target.closest('.qr'); if (b) open(+b.dataset.i, e.ctrlKey) }; addEventListener('contextmenu', e => e.target.id !== 'qq' && e.preventDefault());
})();
