'use strict';
/* ---------- 저장소 분석: 조건별 탭, 드라이브 선택, 개요에서 오가기 ---------- */
/* how: 모든(all), 추가된(made), 수정한(mod), 수정하지 않은(old) 파일. span: 0은 오늘, x는 직접 정한 기간, 나머지는 지금부터 거꾸로 센 날 수.
   kind: 'k:'와 개요의 종류, 또는 'e:'와 확장명 */
const CD = { how: 'made', span: '30', from: '', to: '', kind: '' }, SPANS = ['0', '1', '7', '30', '365', 'x'], CSORT = { all: ['size', false], made: ['made', false], mod: ['mod', false], old: ['size', false] };
/* 이 PC의 시간으로 센 날짜 */
const dayOf = (back = 0) => stamp(Date.now() - back * DAY).slice(0, 10), msOf = (s, add = 0) => { const [y, m, d] = s.split('-').map(Number); return +new Date(y, m - 1, d + add) };
/* 화면에 보이는 시작 날짜와 종료 날짜. 파일에는 마지막으로 수정한 날짜만 있으므로, 수정하지 않은 파일의 기간은 항상 오늘까지입니다. */
const cDays = () => CD.how === 'all' ? ['', ''] : CD.span === 'x' ? [CD.from, CD.how === 'old' ? dayOf() : CD.to] : [dayOf(+CD.span), dayOf()];
function cSrc() {
  const [a, b] = cDays(), x = CD.span === 'x', at = S.drives.find(d => d.id === LV.usage.at), k = CD.kind.slice(2);
  return { of: 'when', path: at?.path || null, by: CD.how, from: a ? x || CD.span === '0' ? msOf(a) : Date.now() - CD.span * DAY : null, to: x && b && b < dayOf() && CD.how !== 'old' ? msOf(b, 1) - 1 : null, kinds: CD.kind[0] === 'k' ? OK.find(o => o[0] === k)[1] : [], ext: CD.kind[0] === 'e' ? k : null };
}
const cSort = () => { LV.usage.sort = [...LV.usage.tab === 'cond' ? CSORT[CD.how] : ['size', false]] };
/* 유형 선택에 넣을 확장명은 개요에서 가져옵니다. */
const cExts = async () => { if (OV.list || LV.usage.tab !== 'cond') return; OV.list = []; try { OV.list = await invoke('overview') } catch { } if (isList() && S.view === 'usage') { drawMain(); paint() } };
const inDrive = p => !LV.usage.at || driveOf(p)?.id === LV.usage.at, uDirs = () => (S.udirs || []).filter(x => inDrive(x.path));

/* 세 탭의 드라이브 선택은 같은 자리에 있고 함께 바뀝니다. */
const opt = (v, n, cur, off) => `<option value="${esc(v)}" ${v === cur ? 'selected' : ''} ${off ? 'disabled' : ''}>${esc(n)}</option>`;
function usageBar() {
  const v = LV.usage, f = (label, html) => `<label>${T(label)}${html}</label>`, sel = (id, l, off) => `<select class="inp" id="${id}" ${off ? 'disabled' : ''}>${l}</select>`, all = CD.how === 'all', [a, b] = cDays(), lim = CD.how === 'old' ? dayOf(2) : dayOf();
  const date = (id, x, off, max) => `<input class="inp" type="date" id="${id}" value="${x}" max="${max}" aria-label="${t(id === 'cda' ? 'ul.ulf' : 'ul.ult')}" ${off ? 'disabled' : ''}>`;
  const exts = [...new Set([...(OV.list || []).filter(x => !v.at || x.id === v.at).flatMap(x => x.exts).sort((p, q) => q[2] - p[2]).map(x => x[0]), ...(CD.kind[0] === 'e' ? [CD.kind.slice(2)] : [])])];
  const cond = v.tab !== 'cond' ? '' : f('cd.how', sel('cdh', ['all', 'made', 'mod', 'old'].map(k => opt(k, t('cd.' + k), CD.how)).join('')))
    + `<div role="group" aria-label="${t('ul.span')}"><span>${T('ul.span')}</span><div class="row">${sel('cds', all ? opt('', t('ul.all'), '') : SPANS.map(k => opt(k, t('cd.s' + k), CD.span, CD.how === 'old' && k < 2)).join(''), all)}${date('cda', a, all, lim)}<span class="ink">~</span>${date('cdb', b, all || CD.how === 'old', dayOf())}</div></div>`
    + f('col.type', sel('cdk', opt('', t('multi.kinds'), CD.kind) + `<optgroup label="${t('col.type')}">${OK.map(([k]) => opt('k:' + k, oName(k), CD.kind)).join('')}</optgroup>${exts.length ? `<optgroup label="${t('ov.ext')}">${exts.map(e => opt('e:' + e, e ? '.' + e : t('ov.noext'), CD.kind)).join('')}</optgroup>` : ''}`));
  return `<div class="bar ulb">${f('ul.drive', sel('cdd', opt('', t('cd.drives'), v.at) + S.drives.map(d => opt(d.id, driveName(d), v.at)).join('')))}${cond}</div>`;
}
const usageHead = () => `<div class="head row"><h1 class="grow">${t('v.usage')}</h1><button class="btn sm" data-a="ovback" ${LV.usage.back ? '' : 'disabled'}>${T('usage.toov', 0, 'back')}</button></div>${usageTabs(LV.usage.dir || !isList() ? '' : `<span class="mute num cn">${t('count', { n: num(S.files) })}, ${size(S.size)}${S.hid ? ` (${t('cd.hid', { n: num(S.hid) })})` : ''}</span>`)}`;
$('#main').addEventListener('change', e => {
  const i = e.target.id, x = e.target.value, n = ['cda', 'cdb'].indexOf(i); if (!['cdd', 'cdh', 'cds', 'cdk'].includes(i) && n < 0) return;
  if (i === 'cdd') { LV.usage.at = x; if (!isList()) { VIEWF.usage(false); return $('#cdd').focus() } }
  if (i === 'cdh') { CD.how = x; if (x === 'old' && (CD.span < 2 || CD.span === 'x' && CD.from > dayOf(2))) CD.span = '30'; cSort() }
  if (i === 'cds') { if (x === 'x') [CD.from, CD.to] = cDays(); CD.span = x }
  if (n >= 0) { if (!x || !e.target.validity.valid) return; const r = cDays(); r[n] = x; [CD.from, CD.to] = r[0] ? r.sort() : r; CD.span = 'x' }
  if (i === 'cdk') CD.kind = x;
  S.sel.clear(); load().then(() => $('#' + i)?.focus());
});
$('#main').addEventListener('focusout', e => { const n = ['cda', 'cdb'].indexOf(e.target.id); if (n >= 0) e.target.value = cDays()[n] });

/* 개요의 항목을 누르면 조건을 넣고 저장소 분석으로 갑니다. 값은 '탭|조건|기간|종류|시작 날짜|종료 날짜' 또는 'big|파일 경로' */
const toUsage = v => `data-see="${esc(v)}" title="${esc(t('ov.see'))}"`;
async function seeUsage(s) {
  const v = LV.usage, [tab, a, b, c, d, e] = s.split('|'); OV.y = $('#ov').scrollTop; Object.assign(v, { tab, at: oNow().id, dir: '' }); if (tab === 'cond') Object.assign(CD, { how: a, span: b || '30', kind: c || '', from: d || '', to: e || '' });
  cSort(); const done = go('usage'); v.back = true; const go1 = $('[data-a=ovback]'); if (go1) go1.disabled = false; await done; if (tab === 'big' && a) { await select([a]); if (!S.sel.size && S.hid) toast(t('cd.bighid')) }
}
A.ovback = () => go('overview');
$('#main').addEventListener('click', e => { const b = e.target.closest('[data-see]'); if (b) seeUsage(b.dataset.see) });
$('#main').addEventListener('keydown', e => { const b = e.key === 'Enter' && e.target.closest?.('[data-see]'); if (b) { e.preventDefault(); seeUsage(b.dataset.see) } });
