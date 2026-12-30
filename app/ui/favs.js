'use strict';
/* 즐겨찾기의 그룹. 그룹은 한 단계만 있고 파일과 폴더를 함께 넣습니다. 그룹별 탭에서는 그룹으로 묶고 지정하지 않은 항목은 맨 아래 "그룹 없음"에 표시합니다. 다른 탭에서는 묶지 않고 그룹 열에 이름을 표시합니다. */

const byGrp = () => S.view === 'favs' && LV.favs.kind === 'grp', grpHot = g => S.marks.groups.some(x => x.name === g && x.hot);
const hotIc = () => `<span class="hot" role="img" title="${t('fg.hot')}" aria-label="${t('fg.hot')}">${ic('warn', 'hot')}</span>`, grpCell = p => { const g = grpOf(p); return g && `<span class="gc">${grpHot(g) ? hotIc() : ''}<span class="cut" title="${esc(g)}">${esc(g)}</span></span>` };
const grpOf = p => S.grpmap.get(low(p)) || '', grpName = g => g || t('fg.none');
/* 그룹 전체를 저장합니다. note를 주면 알림과 함께 실행 취소를 표시합니다. */
async function grpSave(groups, note) { const old = structuredClone(S.marks.groups), ok = await marked('fav_groups', { groups }); if (ok && note) toast(note, t('c.undo'), () => marked('fav_groups', { groups: old })); return ok }
/* 항목을 그룹에 넣습니다. to가 비어 있으면 그룹에서 뺍니다. 즐겨찾기가 아닌 항목은 먼저 추가합니다. */
async function setGrp(l, to) {
  const add = l.filter(p => !isFav(p)); l = l.filter(p => add.includes(p) || grpOf(p) !== to); if (!l.length || add.length && !await marked('fav_set', { paths: add, on: true })) return;
  const k = new Set(l.map(low)), groups = S.marks.groups.map(g => ({ ...g, items: [...g.items.filter(p => !k.has(low(p))), ...(g.name === to ? l : [])] })), o = { n: num(l.length), g: grpName(to) };
  if (!add.length) return grpSave(groups, t(to ? 'fg.moved' : 'fg.out', o)); if (to ? await grpSave(groups) : true) toast(t(to ? 'fg.added' : 'fav.added', o), t('fav.show'), () => go('favs'));
}
/* 그룹의 이름과 중요 표시를 정하는 창 */
function askGrp(title, val, hot, ok, fn) {
  const bad = v => !v ? 'fg.need' : [...S.marks.groups.map(g => g.name).filter(n => n !== val), t('fg.none')].some(n => low(n) === low(v)) ? 'fg.dup' : '', name = () => $('#nm').value.trim().replace(/\s+/g, ' ');
  ask(title, `<label class="fld" for="nm">${T('fg.name')}</label><input class="inp" id="nm" value="${esc(val)}" maxlength="40" autocomplete="off" spellcheck="false"><p class="help bad" id="nmbad" style="min-height:20px"></p><label class="ck fgi"><input type="checkbox" id="ghot" ${hot ? 'checked' : ''}>${ic('warn', 'hot')}${T('fg.hot')}</label>`, ok, () => { const b = bad(name()); if (b) { $('#nmbad').textContent = t(b); return false } fn(name(), $('#ghot').checked) });
  $('#nm').focus(); $('#nm').select(); $('#nm').oninput = () => { const b = name() && bad(name()); $('#nmbad').textContent = b ? t(b) : '' };
}
/* 새 그룹. 항목을 주면 만든 그룹에 바로 넣습니다. */
const newGrp = (l = []) => askGrp(t('fg.new'), '', false, T('make'), async (n, hot) => { if (await grpSave([...S.marks.groups, { name: n, hot, shut: false, items: [] }]) && l.length) setGrp(l, n) });
const renGrp = g => { const was = !!S.marks.groups.find(x => x.name === g).hot; askGrp(t('fg.ren'), g, was, T('save'), (n, hot) => (n !== g || hot !== was) && grpSave(S.marks.groups.map(x => x.name === g ? { ...x, name: n, hot } : x))) };
const delGrp = g => { const x = S.marks.groups.find(x => x.name === g); grpSave(S.marks.groups.filter(y => y !== x), t(x.items.length ? 'fg.gonei' : 'fg.gone', { g })) };
/* 그룹의 순서. to 앞에 놓습니다. to가 비어 있으면 맨 뒤입니다. */
const putGrp = (g, to) => { const l = S.marks.groups.filter(x => x.name !== g), i = l.findIndex(x => x.name === to); l.splice(i < 0 ? l.length : i, 0, S.marks.groups.find(x => x.name === g)); if (l.some((x, i) => x !== S.marks.groups[i])) grpSave(l) };
const shutGrp = (g, on) => { if (!g) { setCfg('favshut', on ?? !cfg('favshut')); return load(true) } grpSave(S.marks.groups.map(x => x.name === g ? { ...x, shut: on ?? !x.shut } : x)) };
const shutAll = on => { setCfg('favshut', on); grpSave(S.marks.groups.map(x => ({ ...x, shut: on }))) };

/* 메뉴 */
const grpSub = l => [...S.marks.groups.map(g => ({ label: g.name, icon: g.hot && 'warn', check: l.every(p => isFav(p) && grpOf(p) === g.name), run: () => setGrp(l, g.name) })), { w: 'fg.none', check: l.every(p => isFav(p) && !grpOf(p)), run: () => setGrp(l, '') }, '-', { w: 'fg.newm', icon: 'plus', run: () => newGrp(l) }];
const grpItem = (l = targets()) => allFav(l) ? [{ w: 'fg.menu', icon: 'layers', sub: grpSub(l) }] : [];
const foldMenu = () => S.marks.groups.length ? [{ w: 'fg.openall', run: () => shutAll(false) }, { w: 'fg.shutall', run: () => shutAll(true) }] : [];
const grpMenu = g => { const l = S.marks.groups, i = l.findIndex(x => x.name === g); return [...(g ? [{ w: 'fg.ren', icon: 'rename', run: () => renGrp(g) }, { w: 'rib.up', off: !i, run: () => putGrp(g, l[i - 1].name) }, { w: 'rib.down', off: i > l.length - 2, run: () => putGrp(g, l[i + 2]?.name) }, '-'] : []), ...foldMenu(), '-', ...(g ? [{ w: 'fg.del', icon: 'trash', run: () => delGrp(g) }] : [{ w: 'fg.newm', icon: 'plus', run: () => newGrp() }])] };

/* 목록 안의 그룹 이름 줄 */
const grpRow = (r, c) => { const n = grpName(r.group); return `<tr class="g fg" data-a="fgtw" data-v="${esc(r.group)}" data-grp="${esc(r.group)}" ${r.group ? 'draggable="true"' : ''}><td colspan="${wide(c)}"><div class="row"><button class="tw${r.shut ? '' : ' o'}" aria-expanded="${!r.shut}" aria-label="${esc(t(r.shut ? 'expand' : 'collapse', { n }))}">${ic('chev')}</button>${r.hot ? hotIc() : ''}<span class="cut">${esc(n)}</span><span class="mute num">${T('count', { n: num(r.n) })}</span>${r.group && !r.n && !r.shut ? `<span class="mute cut">${t('fg.drop')}</span>` : ''}<span class="grow"></span>${r.group ? act3([['fgren', 'rename', 'fg.ren'], ['fgdel', 'trash', 'fg.del']], esc(r.group), r.group).replaceAll(' lk"', '"') : ''}</div></td></tr>` };

/* 끌어서 놓기. 그룹별 탭에서는 그룹만 바꾸고 파일은 이동하지 않습니다. */
const grpAt = e => { const tr = e.target.closest?.('#flist tbody tr'); if (!tr || !byGrp() || !S.marks.groups.length) return null; const r = tr.dataset.i && rowAt(+tr.dataset.i); return tr.dataset.grp ?? (r ? grpOf(r.path) : null) };
const grpGood = e => { const g = grpAt(e); return g != null && drag.files.some(p => grpOf(p) !== g) ? g : null };
function overGrp(e) { const g = grpGood(e); e.dataTransfer.dropEffect = g == null ? 'none' : 'move'; if (g != null) for (const tr of $$('#flist tbody tr')) if ((tr.dataset.grp ?? (tr.dataset.i && grpOf(rowAt(+tr.dataset.i)?.path || ''))) === g) tr.classList.add('dropg') }

Object.assign(A, { fgnew: () => newGrp(), fgtw: v => shutGrp(v), fgren: v => renGrp(v), fgdel: v => delGrp(v) });
