'use strict';
/* 공통 도구: 명령 부르기, 말 가져오기, 크기와 경로 표시 */
const { invoke } = window.__TAURI__.core, { getCurrentWindow } = window.__TAURI__.window, { listen } = window.__TAURI__.event, WIN = getCurrentWindow();
const $ = s => document.querySelector(s), $$ = s => [...document.querySelectorAll(s)];
const esc = s => String(s ?? '').replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);
const ic = (n, c = '') => `<svg class="i${c && ' ' + c}" viewBox="0 0 24 24" aria-hidden="true">${ICONS[n] || ICONS.file}</svg>`;
// 심볼: 32px 이하는 굵게 그린 도안. 바탕은 앱 아이콘과 같은 보라로, 화면 강조색과 별개
const logo = n => `<svg width="${n}" height="${n}" viewBox="0 0 64 64" aria-hidden="true">${n > 32 ? `<rect width="64" height="64" rx="14" fill="#6340bd"/><g transform="translate(0.55 0.93) rotate(32 32 32) translate(32 32) scale(0.93) translate(-32 -32)"><path fill="#fff" d="M12 19.5a4 4 0 0 1 4-4h9.5a4 4 0 0 1 3 1.4l2.7 3.1H48a4 4 0 0 1 4 4V26H12z" transform="translate(0 -1.500) rotate(-22 12 26)"/><path fill="#ffce4a" stroke="#6340bd" stroke-width="1.5" stroke-linejoin="round" d="M14 27.500H47a3 3 0 0 1 3 3V44H14z" transform="rotate(-13.5 12 28)"/><path fill="#ffe9a6" stroke="#6340bd" stroke-width="1.5" stroke-linejoin="round" d="M14 27.500H47a3 3 0 0 1 3 3V44H14z" transform="rotate(-7.5 12 28)"/><path fill="#6340bd" stroke="#6340bd" stroke-width="4.4" stroke-linejoin="round" d="M12 29.5h40V45a4 4 0 0 1-4 4H16a4 4 0 0 1-4-4z"/><path fill="#fff" d="M12 29.5h40V45a4 4 0 0 1-4 4H16a4 4 0 0 1-4-4z"/><circle cx="42" cy="39.5" r="4.6" fill="#ffce4a"/></g>` : `<rect width="64" height="64" rx="14" fill="#6340bd"/><g transform="translate(0.66 1.23) rotate(32 32 32) translate(32 32) scale(0.93) translate(-32 -32)"><path fill="#fff" d="M12 19.5a4 4 0 0 1 4-4h9.5a4 4 0 0 1 3 1.4l2.7 3.1H48a4 4 0 0 1 4 4V26H12z" transform="translate(0 -1.500) rotate(-26 12 26)"/><path fill="#ffce4a" stroke="#6340bd" stroke-width="2.6" stroke-linejoin="round" d="M14 27.500H47a3 3 0 0 1 3 3V44H14z" transform="rotate(-13 12 28)"/><path fill="#6340bd" stroke="#6340bd" stroke-width="6.8" stroke-linejoin="round" d="M12 29.5h40V45a4 4 0 0 1-4 4H16a4 4 0 0 1-4-4z"/><path fill="#fff" d="M12 29.5h40V45a4 4 0 0 1-4 4H16a4 4 0 0 1-4-4z"/><circle cx="41.5" cy="40" r="5.6" fill="#ffce4a"/></g>`}</svg>`;
const KB = 1024, MB = KB * KB, GB = KB * MB, TB = KB * GB;
const size = b => { const [u, n] = b >= TB ? ['TB', TB] : b >= GB ? ['GB', GB] : b >= MB ? ['MB', MB] : ['KB', KB], v = b / n; return u === 'KB' ? Math.ceil(v).toLocaleString() + u : v.toFixed(v >= 10 && u !== 'TB' ? 0 : 1) + u };
const num = n => Number(n).toLocaleString();

/* 말: lang 폴더의 파일. 빠진 말은 한국어로 보여 줍니다. */
let WORDS = {}, KO = {}, ALL = [];
const say = w => (k, o = 0) => (w[k] ?? KO[k] ?? k).replace(/\{(\w+)\}/g, (_, n) => o[n] ?? ''), t = (k, o) => say(WORDS)(k, o);
/* 언어를 바꿔도 배치가 같도록, 모든 언어의 말 가운데 가장 긴 것이 들어갈 자리를 함께 잡습니다. T는 말 하나, room은 여러 말을 이은 문구에 씁니다. all에 이웃한 문구를 모두 주면 서로 폭이 같아집니다. */
const room = (f, icon, all = [f]) => `<span class="w${icon ? ' wi' : ''}"><span>${icon ? ic(icon) : ''}${f(t)}</span>${ALL.map(([l, w]) => all.map(f => `<i lang="${l}" data-w="${esc(f(say(w)).replace(/<[^>]*>/g, ''))}"></i>`).join('')).join('')}</span>`;
const T = (k, o, icon) => room(s => s(k, o), icon);
async function useLang(id, ids = [id]) { const get = async l => { try { return await (await fetch(`lang/${l}.json`)).json() } catch { return {} } }; if (!ALL.length) { KO = await get('ko'); ALL = await Promise.all(ids.map(async l => [l, l === 'ko' ? KO : await get(l)])) } WORDS = ALL.find(x => x[0] === id)?.[1] || await get(id); document.documentElement.lang = id }

/* 경로. Windows에서는 대문자와 소문자를 가리지 않습니다. */
const low = p => p.toLowerCase(), same = (a, b) => low(a) === low(b);
const SEP = p => p.includes('\\') ? '\\' : '/';
const within = (p, d) => same(p, d) || low(p).startsWith(low(d.endsWith(SEP(d)) ? d : d + SEP(p)));
const base = p => p.replace(/[\\/]+$/, '').split(/[\\/]/).pop() || p;
const parent = p => { const s = SEP(p), q = p.replace(/[\\/]+$/, ''), i = q.lastIndexOf(s); if (i < 0) return null; const r = q.slice(0, i); return /^[A-Za-z]:$/.test(r) ? r + s : r || s };

/* 알림과 대화 상자 */
let toastT = 0, toastFn = null;
const hideToast = () => { try { $('#toast').hidePopover() } catch {} };
function toast(msg, btn, fn) { const e = $('#toast'); clearTimeout(toastT); toastFn = fn; e.innerHTML = `<span>${esc(msg)}</span>${btn ? `<button data-a="toastgo">${esc(btn)}</button>` : ''}`; try { e.hidePopover(); e.showPopover() } catch {} toastT = setTimeout(hideToast, 6000) }
const D = $('#dlg');
function dlg(title, html, wide) { closeFrom(0); D.className = wide === true ? 'wide' : wide || ''; D.innerHTML = `<header><h1>${title}</h1><button class="btn quiet sm" data-a="dclose">${T('close')}</button></header>${html}`; if (!D.open) D.showModal(); D.scrollTop = 0 }
D.onpointerdown = e => { if (e.target !== D || D.className === 'lock') return; const r = D.getBoundingClientRect(); if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) D.close() };
