# Microsoft Store에 올릴 MSIX를 만듭니다: pwsh store/pack.ps1 -Out <폴더>. 먼저 FFmpeg를 받고(store/ffmpeg.js) 프로그램과 shell을 빌드해 두어야 합니다.
# 서명하지 않은 패키지를 올리면 Microsoft가 서명합니다. -Test는 이 PC에서만 믿는 인증서로 서명한 시험용 패키지를 하나 더 만듭니다.
param([string]$Out = "$PSScriptRoot/../target/store", [switch]$Test)
$ErrorActionPreference = 'Stop'; $root = (Resolve-Path "$PSScriptRoot/..").Path; $bin = "$root/target/release"
New-Item $Out -ItemType Directory -Force | Out-Null; $Out = (Resolve-Path $Out).Path; $dir = "$Out/package"; if (Test-Path $dir) { Remove-Item $dir -Recurse -Force }; New-Item "$dir/Assets" -ItemType Directory -Force | Out-Null
$kit = (Get-ChildItem 'C:/Program Files (x86)/Windows Kits/10/bin/10.*/x64/makeappx.exe' | Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1).DirectoryName
$ver = ([regex]'(?m)^version = "(\d+\.\d+\.\d+)"').Match((Get-Content "$root/Cargo.toml" -Raw)).Groups[1].Value + '.0'
Copy-Item "$bin/filebrook.exe", "$bin/shell.dll" $dir; Copy-Item "$Out/ffmpeg" "$dir/ffmpeg" -Recurse
$xml = (Get-Content "$PSScriptRoot/AppxManifest.xml" -Raw).Replace('Version="0.0.0.0"', "Version=`"$ver`"")

# 아이콘: 화면 배율과 크기마다 한 장씩 만듭니다.
Add-Type -AssemblyName System.Drawing; $icon = [Drawing.Image]::FromFile("$root/app/icons/icon.png")
function Draw([string]$name, [int]$size, [double]$part = 1) {
  $b = New-Object Drawing.Bitmap $size, $size; $g = [Drawing.Graphics]::FromImage($b); $g.InterpolationMode = 'HighQualityBicubic'; $g.PixelOffsetMode = 'HighQuality'; $n = [int]($size * $part); $at = [int](($size - $n) / 2)
  $g.DrawImage($icon, $at, $at, $n, $n); $g.Dispose(); $b.Save("$dir/Assets/$name.png"); $b.Dispose()
}
foreach ($s in 100, 125, 150, 200, 400) { Draw "StoreLogo.scale-$s" ([int](50 * $s / 100)); Draw "Square44x44Logo.scale-$s" ([int](44 * $s / 100)); Draw "Square150x150Logo.scale-$s" ([int](150 * $s / 100)) 0.6 }
foreach ($s in 16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 256) { foreach ($k in '', '_altform-unplated', '_altform-lightunplated') { Draw "Square44x44Logo.targetsize-$s$k" $s } }
$icon.Dispose()

function Pack([string]$body, [string]$file) {
  [IO.File]::WriteAllText("$dir/AppxManifest.xml", $body)
  & "$kit/makepri.exe" createconfig /cf "$Out/pri.xml" /dq en-US /o | Out-Null; $c = [xml](Get-Content "$Out/pri.xml" -Raw); $p = $c.SelectSingleNode('/resources/packaging'); if ($p) { [void]$c.resources.RemoveChild($p) }; $c.Save("$Out/pri.xml")
  Remove-Item "$dir/resources.pri" -ErrorAction SilentlyContinue; & "$kit/makepri.exe" new /pr $dir /cf "$Out/pri.xml" /mn "$dir/AppxManifest.xml" /of "$dir/resources.pri" /o | Out-Null; if ($LASTEXITCODE) { throw 'makepri' }
  & "$kit/makeappx.exe" pack /o /d $dir /p $file | Select-Object -Last 3; if ($LASTEXITCODE) { throw 'makeappx' }
}
Pack $xml "$Out/Filebrook_${ver}_x64.msix"
if ($Test) {
  $alias = '<uap3:Extension Category="windows.appExecutionAlias" Executable="filebrook.exe" EntryPoint="Windows.FullTrustApplication"><uap3:AppExecutionAlias><desktop:ExecutionAlias Alias="filebrook-test.exe" /></uap3:AppExecutionAlias></uap3:Extension>'
  Pack $xml.Replace('<!-- 시험용 별칭 -->', $alias) "$Out/test.msix"
  $c = New-SelfSignedCertificate -Type Custom -Subject 'CN=69C60EB7-EEB5-42AD-A2F9-D4B3ED25CEAE' -KeyUsage DigitalSignature -CertStoreLocation Cert:\CurrentUser\My -TextExtension @('2.5.29.37={text}1.3.6.1.5.5.7.3.3', '2.5.29.19={text}')
  Export-Certificate -Cert $c -FilePath "$Out/test.cer" | Out-Null; foreach ($s in 'TrustedPeople', 'Root') { Import-Certificate -FilePath "$Out/test.cer" -CertStoreLocation "Cert:\LocalMachine\$s" | Out-Null }
  & "$kit/signtool.exe" sign /fd SHA256 /sha1 $c.Thumbprint "$Out/test.msix"; if ($LASTEXITCODE) { throw 'signtool' }
}
Get-ChildItem $Out -Filter *.msix | ForEach-Object { "$($_.Name) $($_.Length) $((Get-FileHash $_.FullName).Hash)" }
