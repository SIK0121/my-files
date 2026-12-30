// Store 패키지에 넣을 FFmpeg를 내려받습니다: node store/ffmpeg.js <둘 폴더>. 주소와 지문은 GitHub 버전이 쓰는 것(core/src/convert.rs)과 같습니다.
// 라이선스는 정보 창에서 볼 수 있도록 app/ui/ffmpeg.txt로도 둡니다(저장소에는 올리지 않음). 프로그램을 빌드하기 전에 실행하세요.
const { execFileSync } = require('child_process'), crypto = require('crypto'), fs = require('fs'), os = require('os'), path = require('path');
const to = path.resolve(process.argv[2]), src = fs.readFileSync(path.join(__dirname, '../core/src/convert.rs'), 'utf8'), of = k => src.match(new RegExp(`${k}: &str = "([^"]+)"`))[1];
(async () => {
  const url = of('TOOL_URL'), r = await fetch(url); if (!r.ok) throw Error(`${r.status} ${url}`); const b = Buffer.from(await r.arrayBuffer()); if (crypto.createHash('sha256').update(b).digest('hex') !== of('TOOL_SHA')) throw Error('지문이 다름');
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'ff-')); fs.writeFileSync(path.join(tmp, 'f.zip'), b);
  if (process.platform === 'win32') execFileSync(path.join(process.env.SystemRoot, 'System32/tar.exe'), ['-xf', 'f.zip'], { cwd: tmp }); else execFileSync('unzip', ['-q', 'f.zip'], { cwd: tmp });
  const d = path.join(tmp, fs.readdirSync(tmp).find(x => x !== 'f.zip')); fs.mkdirSync(to, { recursive: true });
  for (const n of fs.readdirSync(path.join(d, 'bin'))) if (n === 'ffmpeg.exe' || n.endsWith('.dll')) fs.copyFileSync(path.join(d, 'bin', n), path.join(to, n)); // LGPL 3.0은 GPL 3.0에 조항을 더한 것이라 두 글을 함께 둡니다.
  const lic = fs.readFileSync(path.join(d, 'LICENSE.txt'), 'utf8').trimEnd() + '\n\n\n' + fs.readFileSync(path.join(__dirname, 'gpl-3.0.txt'), 'utf8'); fs.writeFileSync(path.join(to, 'LICENSE.txt'), lic);
  // FFmpeg 안에 함께 빌드된 구성 요소의 이름을 빌드 설정에서 읽습니다.
  const conf = fs.readFileSync(path.join(d, 'bin', fs.readdirSync(path.join(d, 'bin')).find(x => /^avutil-.*\.dll$/.test(x))), 'latin1').match(/--[\w-]+(?:[ =][^\0]*)?--enable-lib[^\0]*/)[0], libs = [...conf.matchAll(/--enable-((?:lib\w[\w-]*)|lcms2|gmp|openal|chromaprint|sdl2|lv2|lzma|zlib|iconv|fontconfig)/g)].map(m => m[1]).sort(); if (libs.length < 20) throw Error('구성 요소를 읽지 못함');
  // 첫 줄은 버전, 둘째 줄은 소스 코드가 있는 곳
  const [, v, , commit] = url.match(/ffmpeg-(n[\d.]+(-\d+)?)-g(\w+)-/); fs.writeFileSync(path.join(__dirname, '../app/ui/ffmpeg.txt'), `${v}\nhttps://github.com/FFmpeg/FFmpeg/tree/${commit} , https://github.com/BtbN/FFmpeg-Builds\n\nThis FFmpeg build includes the following components, each under its own license. Their sources and licenses are listed in the build scripts at https://github.com/BtbN/FFmpeg-Builds/tree/master/scripts.d\n${libs.join(', ')}\n\n${lic}`); fs.rmSync(tmp, { recursive: true });
  console.log(`FFmpeg ${v}: ${fs.readdirSync(to).join(', ')}`);
})().catch(e => { console.error(e); process.exit(1) });
