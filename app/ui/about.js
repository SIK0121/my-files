'use strict';
/* 정보, 라이선스, 외부 전송 기록, 업데이트 확인 */
function dlgAbout() {
  const b = (a, i, k) => `<button class="btn" data-a="${a}">${T(k, 0, i)}</button>`;
  dlg(t('c.about'), `<div class="row" style="gap:16px;padding:10px 0 16px">${logo(56)}<div><b style="font-size:18px;font-weight:680">Filebrook</b><div class="mute">${T('about.v', { v: S.version })}</div></div></div>${newsRow()}<p>${T('about.p')}</p><div class="acts">${b('issue', 'info', 'about.issue')}${b('repo', 'globe', 'about.repo')}${b('pcinfo', 'copy', 'about.sys')}</div>
    <section><h2>${T('about.priv')}</h2><p>${T(S.store ? 'store.priv' : 'about.privp')}</p>${S.store ? '' : `<div class="acts"><button class="btn" data-a="netlog">${T('net.t', 0, 'net')}</button></div>`}</section>
    <section><div class="row"><span class="grow">© 2026 SIK0121 by Jeff</span><button class="btn sm" data-a="lic" aria-expanded="false" aria-controls="licb">${T('about.lic')}</button></div><div id="licb" hidden></div></section>`);
}
/* 글이 길어서 펼칠 때만 읽고, 하나씩 누를 때 채웁니다 */
let LIC = null;
/* Store 버전에는 FFmpeg가 함께 들어 있으므로 그 라이선스도 목록에 넣습니다. ffmpeg.txt는 패키지를 만들 때 store/ffmpeg.js가 둡니다 */
async function licFF() { const x = (await (await fetch('ffmpeg.txt')).text()).replace(/\r/g, ''), [head, ...l] = x.split('\n\n'), [v, home] = head.split('\n'); LIC.list.unshift(['FFmpeg', v, 'LGPL-3.0-or-later', home, [LIC.texts.push(l.join('\n\n')) - 1]]) }
async function licShow(b) {
  const e = $('#licb'), on = e.hidden; e.hidden = !on; b.setAttribute('aria-expanded', on); if (!on || e.children.length) return; if (!LIC) { LIC = await (await fetch('licenses.json')).json(); if (S.store) await licFF() }
  e.innerHTML = `<p class="help">${T('about.own')}</p><pre>${esc(LIC.mine[document.documentElement.lang] || LIC.mine.en)}</pre><h2>${T('about.oss', { n: num(LIC.list.length) })}</h2><div class="lics">${LIC.list.map(([n, v, l], i) => `<details data-i="${i}"><summary><b>${esc(n)}</b> <span class="mute">${esc(v)}</span><span class="mute">${esc(l)}</span></summary></details>`).join('')}</div><p class="help">${T(S.store ? 'store.ff' : 'about.ff')}</p>`;
  e.querySelector('.lics').addEventListener('toggle', x => { const d = x.target; if (!d.open || d.children.length > 1) return; const [, , , home, l] = LIC.list[+d.dataset.i]; d.insertAdjacentHTML('beforeend', `${home ? `<p class="help">${esc(home)}</p>` : ''}${l.map(i => `<pre>${esc(LIC.texts[i])}</pre>`).join('')}`) }, true);
}
const GET = 'github.com<br>release-assets.githubusercontent.com', NETS = [['news', 'api.github.com'], ['update', GET], ['tool', GET]], SENT = ['ip', 'url', 'name', 'accept'];
const stamp = ms => { const d = new Date(ms); return new Date(d - d.getTimezoneOffset() * 6e4).toISOString().slice(0, 19).replace('T', ' ') }, sentOf = l => room(s => esc(l.map(x => s('net.s.' + x)).join(', ')));
const endOf = c => c.end === 'ok' ? T('net.ok', { s: size(c.got) }) : T({ '': 'net.e.half', net: 'net.e.net', none: 'net.e.none', limit: 'net.e.limit', server: 'net.e.server', stop: 'net.e.stop', sha: 'net.e.sha' }[c.end] || 'net.e.other');
async function dlgNet() {
  const l = await invoke('net_list'), th = k => `<th>${T(k)}</th>`;
  dlg(t('net.t'), `<h2>${T('net.what')}</h2><table class="nets"><thead><tr>${['net.do', 'net.when', 'net.to', 'net.sent'].map(th).join('')}</tr></thead><tbody>${NETS.map(([k, to]) => `<tr><td><b>${T('net.' + k)}</b></td><td>${T(`net.${k}.w`)}</td><td>${to}</td><td>${sentOf(SENT)}</td></tr>`).join('')}</tbody></table>
    <p class="help">${T('net.ip')}</p><p class="help">${T('net.cmp')}</p><p class="help">${T('net.web')}</p><p class="help">${T('net.win')}</p>
    <section><div class="row"><h2 class="grow" style="margin:0">${T('net.log')}</h2><button class="btn sm" data-a="netclear" ${l.length ? '' : 'disabled'}>${T('log.clear')}</button></div>
    ${l.length ? `<div class="netl"><table class="nets"><thead><tr>${['net.at', 'net.do', 'net.to', 'net.sent', 'log.r'].map(th).join('')}</tr></thead><tbody>${l.map(c => `<tr><td class="num">${stamp(c.id)}</td><td>${NETS.some(x => x[0] === c.why) ? T('net.' + c.why) : esc(c.why)}</td><td>${c.to.map(esc).join('<br>')}</td><td>${sentOf(c.sent)}</td><td class="${c.end === 'ok' ? '' : 'bad'}">${endOf(c)}</td></tr>`).join('')}</tbody></table></div>` : `<div class="empty"><b>${T('net.no')}</b>${T('net.nop')}</div>`}<p class="help">${T('net.keep')}</p></section>`, true);
}
/* 도구 메뉴의 "업데이트 확인" */
let newsBusy = false;
async function newsCheck() {
  if (upRuns()) { NW.show = true; return drawNews() } if (newsBusy) return; newsBusy = true; toast(t('up.check'));
  try { const r = await invoke('news_check'); Object.assign(NW, { v: r.v, can: r.can, show: !!r.v, step: { phase: '' } }); drawNews(); if (r.v) hideToast(); else toast(t('up.latest', { v: S.version })) }
  catch (e) { toast(t({ none: 'up.none', limit: 'up.limit', server: 'up.server', nolog: 'net.nolog' }[e] || 'up.net')) } finally { newsBusy = false }
}
const webOpen = what => () => invoke('web_open', { what }).catch(() => toast(t('up.fail')));
Object.assign(A, {
  issue: webOpen('issue'), repo: webOpen('repo'), lic: (_, b) => licShow(b), netlog: () => dlgNet(),
  netclear: () => ask(t('net.t'), `<p>${T('net.clearp')}</p>`, T('log.clear'), async () => { try { await invoke('net_clear') } catch { toast(t('w.other')) } dlgNet() }, 'danger'),
  pcinfo: async () => {
    try {
      const i = await invoke('pc_info'); await navigator.clipboard.writeText([`Filebrook ${S.version}`, i.windows, `WebView2 ${i.web}`, t('about.scr', { v: i.screens.map(([w, h, s]) => `${w}×${h} ${s}%`).join(', ') }), t('about.lang', { v: document.documentElement.lang })].join('\r\n')); toast(t('about.copied'));
    } catch { toast(t('about.nocopy')) }
  },
});
