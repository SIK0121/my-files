// 찍은 장소 표(cities.bin, cities.txt, admin.txt, korea.bin, korea.txt)를 만듭니다. 만든 표를 저장소에 넣어 두므로 평소에는 실행할 일이 없습니다.
// node core/places/make.js <아래 파일을 받아 둔 폴더>
//   cities5000.json            GeoNames(CC BY 4.0). PyPI의 geonamescache 묶음 안에 있음
//   ne_10m_admin_1_states_provinces.geojson, ne_10m_populated_places.geojson   Natural Earth(퍼블릭 도메인), github.com/nvkelso/natural-earth-vector (naturalearth.s3.amazonaws.com/10m_cultural의 shapefile을 바꾼 것도 같음)
//   skorea-municipalities-2018-topo-simple.json, skorea-submunicipalities-2018-topo-simple.json   통계청 행정구역 경계(자유 이용), github.com/southkorea/southkorea-maps
const fs = require('fs'), path = require('path'), from = process.argv[2], rd = f => JSON.parse(fs.readFileSync(path.join(from, f), 'utf8')), put = (f, d) => { fs.writeFileSync(path.join(__dirname, f), d); console.log(f, d.length) };
const clean = s => (s || '').normalize('NFC').replace(/[\t\n]/g, ' ').trim(), i24 = (b, at, v) => b.writeIntLE(v, at, 3), shortest = l => [...l].sort((a, b) => a.length - b.length)[0] || '';

/* 스페인어와 인도네시아어는 영어 이름과 다를 때만 적습니다. 비어 있으면 프로그램이 영어 이름을 씁니다. */
const latin = (s, en) => { s = clean(s).replace(/^Municipalidad del? /, ''); return s === en || !/^[A-ZÀ-ÖØ-Þ]/.test(s) || /[^A-Za-zÀ-ÿ0-9 .,'’()\-]/.test(s) ? '' : s };
/* ---------- 세계: 도시와 시도 ---------- */
const areas = new Map(), names = new Map(); for (const { properties: p, geometry: g } of rd('ne_10m_admin_1_states_provinces.geojson').features) {
  const rings = g.type === 'Polygon' ? g.coordinates : g.coordinates.flat(), xs = rings.flat(), key = p.adm1_code, lim = (f, i) => xs.reduce((m, x) => f(m, x[i]), xs[0][i]);
  names.set(key, [clean(p.name_en || p.name), clean(p.name_ko), clean(p.name_ja), p.iso_a2 === 'TH' ? clean(p.name_local).replace(/^จังหวัด/, '') : '', latin(p.name_es, clean(p.name_en || p.name)), latin(p.name_id, clean(p.name_en || p.name))]);
  if (!areas.has(p.iso_a2)) areas.set(p.iso_a2, []); areas.get(p.iso_a2).push({ key, rings, box: [lim(Math.min, 0), lim(Math.min, 1), lim(Math.max, 0), lim(Math.max, 1)] });
}
for (const [k, ...n] of [['GB.ENG', 'England', '잉글랜드', 'イングランド', 'อังกฤษ', 'Inglaterra', 'Inggris'], ['GB.SCT', 'Scotland', '스코틀랜드', 'スコットランド', 'สกอตแลนด์', 'Escocia', 'Skotlandia'], ['GB.WLS', 'Wales', '웨일스', 'ウェールズ', 'เวลส์', 'Gales'], ['GB.NIR', 'Northern Ireland', '북아일랜드', '北アイルランド', 'ไอร์แลนด์เหนือ', 'Irlanda del Norte', 'Irlandia Utara']]) names.set(k, n);
const inside = (rings, x, y) => rings.reduce((o, r) => { for (let i = 0, j = r.length - 1; i < r.length; j = i++) if (r[i][1] > y !== r[j][1] > y && x < (r[j][0] - r[i][0]) * (y - r[i][1]) / (r[j][1] - r[i][1]) + r[i][0]) o = !o; return o }, false);
const known = new Map(); for (const { properties: p } of rd('ne_10m_populated_places.geojson').features) if (p.GEONAMESID > 0) known.set(p.GEONAMESID, [clean(p.NAME_KO), clean(p.NAME_JA), p.NAME_ES, p.NAME_ID]);
const HAN = /^[가-힣0-9·\- ]+$/, KANA = /^[ァ-ヿー・＝ ]+$/, KANJI = /^[一-龥々ヶケノぁ-ん]+$/, THAI = /^[฀-๿ .]+$/;
/* 일본 지명의 로마자를 외래어 표기법에 따라 한글로 적습니다. */
const KO = (() => {
  const row = (r, v) => Object.fromEntries('a i u e o'.split(' ').map((x, i) => [r + x, v[i]])), yo = (r, v) => Object.fromEntries(['a', 'u', 'o'].map((x, i) => [r + x, v[i]]));
  const mid = { ...row('', '아이우에오'), ...row('k', '카키쿠케코'), ...row('g', '가기구게고'), ...row('s', '사시스세소'), shi: '시', ...yo('sh', '샤슈쇼'), ...row('z', '자지즈제조'), ji: '지', ...yo('j', '자주조'), ...row('t', '타치쓰테토'), chi: '치', ...yo('ch', '차추초'), tsu: '쓰', ...row('d', '다지즈데도'), ...row('n', '나니누네노'), ...row('h', '하히후헤호'), fu: '후', ...row('b', '바비부베보'), ...row('p', '파피푸페포'), ...row('m', '마미무메모'), ...row('r', '라리루레로'), ...yo('y', '야유요'), wa: '와', wo: '오', ...yo('ky', '캬큐쿄'), ...yo('gy', '갸규교'), ...yo('ny', '냐뉴뇨'), ...yo('hy', '햐휴효'), ...yo('by', '뱌뷰뵤'), ...yo('py', '퍄퓨표'), ...yo('my', '먀뮤묘'), ...yo('ry', '랴류료') };
  const first = { ...row('k', '가기구게고'), ta: '다', te: '데', to: '도', chi: '지', ...yo('ch', '자주조'), ...yo('ky', '갸규교') };
  return en => {
    let s = en.toLowerCase().normalize('NFD').replace(/\u0304|\u0302/g, '').normalize('NFC').replace(/['’]/g, '|'), o = '';
    if (/[^a-z|\- ]/.test(s)) return '';
    const last = n => { const c = o.charCodeAt(o.length - 1); if (!(c >= 0xac00 && (c - 0xac00) % 28 === 0)) return false; o = o.slice(0, -1) + String.fromCharCode(c + n); return true };
    for (let head = true; s;) { if (/^[|\- ]/.test(s)) { head = s[0] !== '|'; if (s[0] === ' ') o += ' '; s = s.slice(1); continue } const k = [3, 2, 1].map(n => s.slice(0, n)).find(x => mid[x]); if (k) { o += head && first[k] || mid[k]; s = s.slice(k.length); head = false } else if (/^([kstpc])\1|^tch/.test(s) && last(19)) s = s.slice(1); else if (/^[nm](?![aiueoy])/.test(s) && last(4)) s = s.slice(1); else return '' }
    return o;
  };
})();
const rows = Object.values(rd('cities5000.json')).filter(c => c.countrycode !== 'KR').map(c => {
  const a = c.alternatenames.map(clean), k = known.get(c.geonameid) || ['', ''], jp = c.countrycode === 'JP', kanji = a.filter(x => KANJI.test(x) && /[一-龥]/.test(x)), gn = c.countrycode + '.' + c.admin1code;
  const ja = jp ? [...kanji.filter(x => /[市区町村]$/.test(x))].sort((x, y) => y.length - x.length)[0] || k[1] || shortest(kanji) : k[1] || shortest(a.filter(x => KANA.test(x)));
  let ko = k[0] || shortest(a.filter(x => HAN.test(x))); if (jp) { const own = KO(clean(c.name).replace(/-(shi|ku|cho|machi|mura|son)$/i, '')), end = { 市: '시', 区: '구' }[ja.slice(-1)] || ''; ko = ko ? ko.replace(/ /g, '') : own; if (ko && end && !ko.endsWith(end)) ko += end }
  const area = names.has(gn) ? gn : c.countrycode === 'SG' ? '' : (areas.get(c.countrycode) || []).find(({ box: b, rings }) => c.longitude >= b[0] && c.longitude <= b[2] && c.latitude >= b[1] && c.latitude <= b[3] && inside(rings, c.longitude, c.latitude))?.key;
  return { lat: c.latitude, lon: c.longitude, cc: c.countrycode, gn, area, pop: c.population, n: [clean(c.name), ko, ja, shortest(a.filter(x => THAI.test(x))), latin(k[2], clean(c.name)), latin(k[3], clean(c.name))] };
}).sort((x, y) => x.lat - y.lat || x.lon - y.lon);
/* 바닷가라 경계 밖에 놓인 도시는 같은 시도의 다른 도시들을 따릅니다. */
const vote = new Map(); for (const r of rows) if (r.area) { const m = vote.get(r.gn) || vote.set(r.gn, new Map()).get(r.gn); m.set(r.area, (m.get(r.area) || 0) + 1) }
for (const r of rows) { if (r.area === undefined) r.area = [...(vote.get(r.gn) || [])].sort((x, y) => y[1] - x[1])[0]?.[0] || ''; r.a = r.cc + '|' + r.area }
/* 대도시 안의 동네(파리 16구 등)는 대도시 이름으로 적습니다. 일본은 구와 시를 그대로 적습니다. */
for (const p of rows.filter(r => r.pop >= 3e5 && r.cc !== 'JP').sort((x, y) => y.pop - x.pop)) if (!p.big) { const far = Math.min(25, .0075 * Math.sqrt(p.pop)) / 111.2, c = Math.cos(p.lat * Math.PI / 180); for (const r of rows) if (r !== p && !r.big && r.a === p.a && r.pop < p.pop && Math.abs(r.lat - p.lat) < far && Math.hypot(r.lat - p.lat, (r.lon - p.lon) * c) < far) r.big = p }
for (const r of rows) if (r.big) r.n = r.big.n;
if (process.argv[3]) for (const r of rows) if (r.cc === 'JP' && r.pop > 150000) console.log(r.n.join(' '), KO(r.n[0]));
const used = [...new Set(rows.map(r => r.a))].sort(), at = new Map(used.map((k, i) => [k, i])), trim = l => l.join('\t').replace(/\t+$/, '');
const city = Buffer.alloc(rows.length * 8); rows.forEach((r, i) => { i24(city, i * 8, Math.round(r.lat * 1e4)); i24(city, i * 8 + 3, Math.round(r.lon * 1e4)); city.writeUInt16LE(at.get(r.a), i * 8 + 6) });
put('cities.bin', city); put('cities.txt', Buffer.from(rows.map(r => trim(r.n)).join('\n'))); put('admin.txt', Buffer.from(used.map(k => trim([k.slice(0, 2), ...(names.get(k.slice(3)) || [])])).join('\n')));

/* ---------- 한국: 시군구 경계. 경계선마다 양쪽의 시군구를 적어 둡니다. ---------- */
const SIDO = { 11: ['Seoul', '서울특별시', 'ソウル特別市'], 21: ['Busan', '부산광역시', '釜山広域市'], 22: ['Daegu', '대구광역시', '大邱広域市'], 23: ['Incheon', '인천광역시', '仁川広域市'], 24: ['Jeonnam-Gwangju', '전남광주통합특별시', '全南光州統合特別市'], 25: ['Daejeon', '대전광역시', '大田広域市'], 26: ['Ulsan', '울산광역시', '蔚山広域市'], 29: ['Sejong', '세종특별자치시', '世宗特別自治市'], 31: ['Gyeonggi', '경기도', '京畿道'], 32: ['Gangwon', '강원특별자치도', '江原特別自治道'], 33: ['North Chungcheong', '충청북도', '忠清北道'], 34: ['South Chungcheong', '충청남도', '忠清南道'], 35: ['Jeonbuk', '전북특별자치도', '全北特別自治道'], 37: ['North Gyeongsang', '경상북도', '慶尚北道'], 38: ['South Gyeongsang', '경상남도', '慶尚南道'], 39: ['Jeju', '제주특별자치도', '済州特別自治道'] }; SIDO[36] = SIDO[24]; // 2026년 7월 1일 통합
const topo = rd('skorea-submunicipalities-2018-topo-simple.json'), name5 = new Map(rd('skorea-municipalities-2018-topo-simple.json').objects.skorea_municipalities_2018_geo.geometries.map(g => [g.properties.code, [g.properties.name_eng, g.properties.name]]));
/* 이 자료 뒤에 바뀐 시군구: 인천의 구 개편(2026년 7월 1일), 군위군의 대구 편입(2023년), 인천 남구의 새 이름(2018년 7월) */
function home({ code, name }) {
  const c = code.slice(0, 5);
  if (c === '23010' && /^(용유|운서|영종)/.test(name)) return ['23', 'Yeongjong-gu', '영종구'];
  if (c === '23010' || c === '23020') return ['23', 'Jemulpo-gu', '제물포구'];
  if (c === '23030') return ['23', 'Michuhol-gu', '미추홀구'];
  if (c === '23080') return /^검단/.test(name) ? ['23', 'Geomdan-gu', '검단구'] : ['23', 'Seohae-gu', '서해구'];
  const [en, ko] = name5.get(c), m = /^(.+시)(.+구)$/.exec(ko); return [ko === '군위군' ? '22' : c.slice(0, 2), c.startsWith('29') ? '' : en, c.startsWith('29') ? '' : m ? m[1] + ' ' + m[2] : ko];
}
const { scale: [sx, sy], translate: [tx, ty] } = topo.transform, arcs = topo.arcs.map(a => { let x = 0, y = 0; return a.map(([dx, dy]) => [(x += dx) * sx + tx, (y += dy) * sy + ty]) });
const towns = [], side = arcs.map(() => []);
for (const g of topo.objects[Object.keys(topo.objects)[0]].geometries) { const h = home(g.properties), key = h.join('|'); let i = towns.findIndex(x => x.key === key); if (i < 0) i = towns.push({ key, h }) - 1; for (const a of g.arcs.flat(Infinity)) side[a < 0 ? ~a : a].push(i) }
/* 약 80m 안에서 점을 줄입니다. */
function thin(p, tol = 8e-4) { if (p.length < 3) return p; const [a, b] = [p[0], p[p.length - 1]], c = Math.cos(36 * Math.PI / 180), dx = (b[0] - a[0]) * c, dy = b[1] - a[1], n = dx * dx + dy * dy; let far = 0, k = 0; for (let i = 1; i < p.length - 1; i++) { const x = (p[i][0] - a[0]) * c, y = p[i][1] - a[1], u = n ? Math.max(0, Math.min(1, (x * dx + y * dy) / n)) : 0, d = Math.hypot(x - u * dx, y - u * dy); if (d > far) { far = d; k = i } } return far > tol ? [...thin(p.slice(0, k + 1), tol).slice(0, -1), ...thin(p.slice(k), tol)] : [a, b] }
const out = []; let points = 0;
arcs.forEach((a, i) => { const s = side[i]; if (!s.length || s.length === 2 && s[0] === s[1]) return; const p = thin(a); if (p.length < 2) return; const b = Buffer.alloc(6 + p.length * 6); b.writeUInt16LE(s[0], 0); b.writeUInt16LE(s[1] ?? 65535, 2); b.writeUInt16LE(p.length, 4); p.forEach(([x, y], j) => { i24(b, 6 + j * 6, Math.round(y * 1e4)); i24(b, 9 + j * 6, Math.round(x * 1e4)) }); points += p.length; out.push(b) });
put('korea.bin', Buffer.concat(out)); put('korea.txt', Buffer.from(towns.map(({ h: [s, en, ko] }) => [...SIDO[s], en, ko].join('\t')).join('\n'))); console.log('도시', rows.length, '시도', used.length, '시군구', towns.length, '경계점', points, '선', out.length);
