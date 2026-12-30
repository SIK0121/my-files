// 언어 파일 검사: 모든 언어의 항목이 같고, 화면이 쓰는 말이 모두 있는지 봅니다.
const fs = require('fs'), dir = __dirname + '/ui/', L = {}; let bad = 0;
for (const f of fs.readdirSync(dir + 'lang')) L[f] = JSON.parse(fs.readFileSync(dir + 'lang/' + f));
const ko = L['ko.json'], say = m => { console.log(m); bad = 1 }, vars = s => (s.match(/\{\w+\}/g) || []).sort().join();
for (const f in L) { for (const k in ko) if (!(k in L[f])) say(`${f}: "${k}" 없음`); else if (vars(L[f][k]) !== vars(ko[k])) say(`${f}: "${k}"의 {값}이 다름`); for (const k in L[f]) if (!(k in ko)) say(`${f}: "${k}"는 ko.json에 없음`) }
const src = fs.readdirSync(dir).filter(f => f.endsWith('.js') && f !== 'icons.js').map(f => fs.readFileSync(dir + f, 'utf8')).join('\n');
for (const m of src.matchAll(/\bt\('([\w.]+)'[,)]/g)) if (!(m[1] in ko)) say(`화면이 쓰는 "${m[1]}" 없음`);
for (const m of src.matchAll(/(?<![\w'])(\w+): \['\w+', '[^']*', (?:\(|\d)/g)) if (!('c.' + m[1] in ko)) say(`기능 "${m[1]}"의 이름 없음`);
for (const k of ['move','copy','dup','rename','mkdir','link','trash','purge','restore','binpurge']) for (const a of ['j.', ...(k === 'mkdir' ? [] : ['t.'])]) if (!(a + k in ko)) say(`"${a + k}" 없음`);
for (const m of src.matchAll(/'((?:ren|tag|tags|multi|usage|favs|fav|dup|text|clean|dual)\.[\w.]*\w)'/g)) if (!(m[1] in ko) && !(m[1] + 'd' in ko)) say(`화면이 쓰는 "${m[1]}" 없음`);
console.log(bad ? '언어 파일을 고쳐 주세요.' : `언어 ${Object.keys(L).length}개, 항목 ${Object.keys(ko).length}개 확인`); process.exit(bad);
