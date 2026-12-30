'use strict';
/* 개요: 드라이브마다 크기와 파일 구성을 그래프와 숫자로 보여 줍니다. 숫자는 스캔한 목록에서 계산합니다. */
const OV = { list: null, at: '', by: 'kind', log: false };
/* 색은 종류마다 정해져 있고 순위가 바뀌어도 그대로입니다. 문서, 텍스트, PDF, 표는 한 색으로 묶습니다. */
const OK = [['image', ['image']], ['video', ['video']], ['doc', ['doc', 'text', 'pdf', 'sheet']], ['music', ['music']], ['zip', ['zip']], ['app', ['app']], ['file', ['file']]];
const oPct = (v, all) => { const p = all ? v / all * 100 : 0; return p > 0 && p < 1 ? t('ov.less') : Math.round(p) + '%' };
const oUsed = d => Math.max(0, d.total - d.free), oInfo = d => (OV.list || []).find(x => x.id === d.id), oNow = () => S.drives.find(d => d.id === OV.at) || S.drives[0];
/* 드라이브 하나의 구성: [종류, 크기, 파일 수]. 스캔하지 않은 부분은 사용 중인 공간에서 빼서 구합니다. */
function oParts(d) {
  const x = oInfo(d); if (!x) return null; const l = OK.map(([k, ks]) => [k, ...ks.reduce((a, y) => { const [n, s] = x.kinds[y] || [0, 0]; return [a[0] + s, a[1] + n] }, [0, 0])]).filter(p => p[1]);
  const rest = oUsed(d) - l.reduce((a, p) => a + p[1], 0); return rest > 0 ? [...l, ['none', rest, 0]] : l;
}
const oKey = k => k === 'none' ? 'ov.rest' : k === 'doc' ? 'ov.doc' : 'kind.' + k, oName = k => t(oKey(k));
const oTip = (n, s, f, p) => `data-ot="${esc(size(s))}" data-on="${esc(n + (p ? ' ' + p : '') + (f ? ', ' + t('count', { n: num(f) }) : ''))}"`;
const oLow = d => d.total && d.free / d.total < .1;
function oCard(d) {
  const used = oUsed(d), l = oParts(d), x = oInfo(d), on = d === oNow();
  const bar = l ? l.map(([k, s, n]) => `<i class="ok-${k}" style="flex-grow:${s / d.total}" ${oTip(oName(k), s, n, oPct(s, d.total))}></i>`).join('') : `<i class="ok-none" style="flex-grow:${used / d.total}" ${oTip(t('ov.used'), used, 0, oPct(used, d.total))}></i>`;
  return `<article class="ovc" role="option" tabindex="${on ? 0 : -1}" aria-selected="${on}" data-od="${esc(d.id)}" title="${esc(t('ov.dbl'))}"><div class="row">${ic(DIC[d.kind])}<b class="cut">${esc(driveName(d))}</b>${d.system ? `<span class="chip">${T('ov.system')}</span>` : ''}<span class="grow"></span>${oLow(d) ? `<span class="bad row lowd">${T('ov.low', 0, 'warn')}</span>` : ''}<span class="mute num">${T('ov.pct', { p: Math.round(used / d.total * 100) })}</span></div>
<div class="seg1" role="img" aria-label="${esc(t('ov.pct', { p: Math.round(used / d.total * 100) }))}">${bar}<i class="free" style="flex-grow:${d.free / d.total}" ${oTip(t('ov.free'), d.free, 0, oPct(d.free, d.total))}></i></div>
<div class="ovn"><div><span>${T('ov.used')}</span><b>${size(used)}</b></div><div><span>${T('ov.free')}</span><b>${size(d.free)}</b></div><div><span>${T('ov.total')}</span><b>${size(d.total)}</b></div></div>${hLine(d)}</article>`;
}
function oDetail(d) {
  const x = oInfo(d), l = oParts(d), used = oUsed(d), open = `<button class="btn sm" data-a="ovopen" data-v="${esc(d.path)}">${T('ov.open', 0, 'folderopen')}</button>`;
  const head = `<div class="row ovh"><h2 class="cut">${esc(driveName(d))}</h2><span class="mute">${room(s => [s('d.' + d.kind), esc(d.fs)].filter(Boolean).join(', '))}</span><span class="grow"></span>${open}</div>${hBox(d)}`;
  if (!x) return head + `<div class="empty"><b>${T(S.index ? 'ov.not' : 'usage.need')}</b><br><button class="btn primary" data-a="cmd" data-v="firstscan">${T('search.go')}</button></div>`;
  const rank = [...l].sort((a, b) => (a[0] === 'none') - (b[0] === 'none') || b[1] - a[1]), top = Math.max(...rank.map(p => p[1])), ext = OV.by === 'ext', sum = x.exts.reduce((a, e) => [a[0] + e[1], a[1] + e[2]], [0, 0]), et = x.exts[0]?.[2] || 0;
  const row = (c, n, s, f, m, see) => `<tr ${see ? `class="see" tabindex="0" ${toUsage('cond|all||' + see)}` : ''}><td><span class="row">${ext ? '' : `<i class="sw ok-${c}"></i>`}<span class="cut" title="${esc(n)}">${esc(n)}</span></span></td><td><span class="ob"><i class="ok-${c}" style="width:${m ? s / m * 100 : 0}%"></i></span></td><td class="n">${size(s)}</td><td class="n">${f ? t('count', { n: num(f) }) : ''}</td><td class="n">${oPct(s, used)}</td></tr>`;
  const rows = ext ? x.exts.map(([e, f, s]) => row('ext', e ? '.' + e : t('ov.noext'), s, f, et, 'e:' + e)).join('') + (x.files > sum[0] ? row('file', t('ov.other'), x.size - sum[1], x.files - sum[0], et) : '') : rank.map(([k, s, f]) => row(k, oName(k), s, f, top, k !== 'none' && 'k:' + k)).join('');
  const seg = l.map(([k, s, n]) => `<i class="ok-${k}" style="flex-grow:${s / used}" ${oTip(oName(k), s, n, oPct(s, used))} ${k === 'none' ? '' : `data-see="cond|all||k:${k}"`}><span>${s / used >= .07 ? oPct(s, used) : ''}</span></i>`).join('');
  const tile = (n, v, h, see) => `<button class="ot see" ${toUsage(see)}><span class="row"><span class="grow cut">${n}</span>${ic('right')}</span><b class="cut">${v}</b><small class="cut">${h}</small></button>`, ym = Math.max(1, ...x.years.map(y => y[2]));
  return head + `<div class="ots">${tile(t('ov.files'), num(x.files), size(x.size), 'cond|all')}${tile(t('ov.dirs'), num(x.dirs), t('ov.avg', { n: num(Math.round(x.files / Math.max(1, x.dirs))) }), 'dir')}${tile(t('ov.fresh'), num(x.fresh[0]), size(x.fresh[1]), 'cond|made|30')}${tile(t('ov.old'), num(x.old[0]), size(x.old[1]), 'cond|old|365')}${x.big ? tile(t('ov.big'), size(x.big.size), esc(base(x.big.path)), 'big|' + x.big.path) : ''}</div>
<div class="ovg"><section><div class="row"><h3 class="grow">${T('ov.mix')}</h3><div class="seg">${['kind', 'ext'].map(k => `<button data-a="ovby" data-v="${k}" aria-pressed="${OV.by === k}">${T('ov.by.' + k)}</button>`).join('')}</div></div>${ext ? '' : `<div class="seg2">${seg}</div>`}<table class="ovt"><colgroup><col style="width:32%"><col><col style="width:78px"><col style="width:92px"><col style="width:76px"></colgroup><thead><tr><th>${T(ext ? 'ov.ext' : 'col.type')}</th><th></th><th class="n">${T('col.size')}</th><th class="n">${T('usage.files')}</th><th class="n">${T('ov.share')}</th></tr></thead><tbody>${rows}</tbody></table>${x.part ? `<p class="help">${T('ov.part')}</p>` : ''}</section>
<div class="ovr"><section><h3>${T('ov.years')}</h3><div class="oy">${x.years.map(([y, f, s]) => `<div ${f ? `class="see" tabindex="0" data-see="cond|mod|x||${y ? y + '-01-01' : ''}|${[(y || (x.years[1]?.[0] || 1) - 1) + '-12-31', dayOf()].sort()[0]}"` : ''} ${oTip(y ? String(y) : t('ov.before', { y: x.years[1]?.[0] || '' }), s, f)}><span class="num">${s ? size(s) : ''}</span><i style="height:${s ? Math.max(2, s / ym * 96) : 0}px"></i><small class="num">${y || t('ov.until', { y: (x.years[1]?.[0] || 1) - 1 })}</small></div>`).join('')}</div></section>
<section><h3>${T('ov.tops')}</h3><ul class="otl">${x.tops.map(f => `<li tabindex="0" data-odir="${esc(f.path)}" title="${esc(t('ov.dirdbl'))}">${ic(iconOf(f.path))}<span class="cut">${esc(nameOf(f.path))}</span><span class="ob"><i class="ok-ext" style="width:${f.size / Math.max(1, x.tops[0].size) * 100}%"></i></span><span class="num">${size(f.size)}</span></li>`).join('')}</ul></section></div></div>`;
}
VIEWF.overview = async (read = true) => {
  if (read) { await hRead(); try { OV.list = await invoke('overview') } catch { OV.list = null } if (S.view !== 'overview') return }
  const y = $('#ov')?.scrollTop ?? (OV.y || 0), foc = document.activeElement?.closest?.('.ovc') != null, d = oNow(); OV.at = d?.id || '';
  const list = () => `<div class="ovs" role="listbox" aria-label="${t('ov.list')}">${S.drives.map(oCard).join('')}</div>${d ? `<div class="ovd">${oDetail(d)}</div>` : ''}`;
  $('#main').innerHTML = `<div class="head row"><h1 class="grow">${t('v.overview')}</h1>${OV.log ? '' : `<button class="btn sm" data-a="cmd" data-v="firstscan">${T(S.index ? 'ov.again' : 'search.go', 0, 'scan')}</button>`}</div>${vtabs('ovtab', [['', 'ov.now', !OV.log], ['1', 'ov.log', OV.log]])}<div id="ov">${OV.log ? '' : list()}</div>`;
  if (OV.log) return drawLog(read);
  $('#ov').scrollTop = y; OV.y = 0; if (foc) $('.ovc[aria-selected=true]')?.focus({ preventScroll: true });
};
const ovPick = id => { if (OV.at !== id) { OV.at = id; VIEWF.overview(false) } };
Object.assign(A, { ovopen: v => openDir(v), ovby: v => { OV.by = v; VIEWF.overview(false) } });
{
  const m = $('#main'), tip = $('#tip');
  /* 두 번 클릭이 끊기지 않도록, 이미 선택한 드라이브는 다시 그리지 않습니다. */
  m.addEventListener('pointerdown', e => { const c = e.target.closest('.ovc'); if (c && e.button === 0) { const id = c.dataset.od; ovPick(id); const n = $(`.ovc[data-od="${CSS.escape(id)}"]`); setTimeout(() => n?.focus({ preventScroll: true })) } });
  m.addEventListener('dblclick', e => { const c = e.target.closest('.ovc'), f = e.target.closest('[data-odir]'); if (c) openDir(S.drives.find(d => d.id === c.dataset.od).path); else if (f) openDir(f.dataset.odir) });
  m.addEventListener('keydown', e => {
    const c = e.target.closest?.('.ovc'), f = e.target.closest?.('[data-odir]'); if (e.key === 'Enter' && (c || f)) { e.preventDefault(); return c ? openDir(S.drives.find(d => d.id === c.dataset.od).path) : openDir(f.dataset.odir) }
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key]; if (!c || !step) return; e.preventDefault(); const i = S.drives.findIndex(d => d.id === c.dataset.od) + step; if (S.drives[i]) ovPick(S.drives[i].id);
  });
  /* 그래프 조각의 값 */
  m.addEventListener('pointermove', e => { const b = e.target.closest('[data-ot]'); if (!b) { if (tip.dataset.o) { tip.hidden = true; delete tip.dataset.o } return } tip.dataset.o = 1; tip.hidden = false; tip.innerHTML = `<b>${esc(b.dataset.ot)}</b> ${esc(b.dataset.on)}`; const z = zoom(), a = $('#app').getBoundingClientRect(), w = tip.offsetWidth; tip.style.left = Math.min((e.clientX - a.left) / z + 12, a.width / z - w - 8) + 'px'; tip.style.top = (e.clientY - a.top) / z - 40 + 'px' });
  m.addEventListener('pointerleave', () => { if (tip.dataset.o) { tip.hidden = true; delete tip.dataset.o } });
}
