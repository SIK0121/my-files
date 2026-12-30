// 릴리스에 올릴 파일 두 개를 만듭니다: 설치 파일과 latest.json("지금 업데이트"가 읽는 파일).
// node app/release.js 나올폴더   (먼저 createUpdaterArtifacts를 켜고 빌드해야 .sig가 생깁니다)
const fs = require('fs'), path = require('path'), root = path.join(__dirname, '..');
const version = () => fs.readFileSync(path.join(root, 'Cargo.toml'), 'utf8').match(/^version = "(.+)"/m)[1];
const setup = v => path.join(root, 'target/release/bundle/nsis', `My Files_${v}_x64-setup.exe`);
/* 공개 키와 서명에는 같은 번호(8바이트)가 들어 있습니다. 다르면 이미 설치한 프로그램이 업데이트를 거부합니다. */
const keyId = b64 => Buffer.from(Buffer.from(b64, 'base64').toString().split('\n')[1], 'base64').subarray(2, 10).toString('hex');
const latest = (v, sig, url, notes = '') => ({ version: v, notes, pub_date: new Date().toISOString(), platforms: { 'windows-x86_64': { signature: sig, url } } });
module.exports = { version, setup, keyId, latest };

if (require.main === module) {
  const out = process.argv[2], v = version(), conf = JSON.parse(fs.readFileSync(path.join(__dirname, 'tauri.conf.json'), 'utf8')).plugins.updater, stop = m => { console.log(`::error::${m}`); process.exit(1) };
  const tag = process.env.GITHUB_REF_NAME; if (tag && tag !== 'v' + v) stop(`태그(${tag})와 Cargo.toml의 버전(${v})이 다릅니다.`); if (!fs.readFileSync(path.join(root, 'docs/release-notes.md'), 'utf8').includes(`My Files ${v}`)) stop(`docs/release-notes.md가 ${v}의 내용이 아닙니다.`); if (!conf.pubkey) stop('app/tauri.conf.json에 공개 키가 없습니다.'); if (!process.env.TAURI_SIGNING_PRIVATE_KEY) stop('저장소의 비밀 칸(Actions secrets)에 TAURI_SIGNING_PRIVATE_KEY가 없습니다.');
  if (out) {
    const sig = fs.readFileSync(setup(v) + '.sig', 'utf8').trim(), name = `MyFiles-${v}-setup.exe`; if (keyId(sig) !== keyId(conf.pubkey)) stop('비밀 칸의 서명 키와 프로그램에 든 공개 키가 짝이 아닙니다.');
    fs.mkdirSync(out, { recursive: true }); fs.copyFileSync(setup(v), path.join(out, name)); fs.writeFileSync(path.join(out, 'latest.json'), JSON.stringify(latest(v, sig, conf.endpoints[0].replace('/latest/download/latest.json', `/download/v${v}/${name}`)), null, 1)); console.log(fs.readFileSync(path.join(out, 'latest.json'), 'utf8'));
  }
}
