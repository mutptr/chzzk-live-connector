# Native Messaging 호스트 (배포용). exe를 이 스크립트와 같은 폴더에 둔다.
#   인스톨:   .\native-host-dist.ps1
#   언인스톨: .\native-host-dist.ps1 -Uninstall

param([switch]$Uninstall)

$HostName = "nliveconnector_1.0.0.0"
$ManifestPath = "$PSScriptRoot\$HostName.json"
$RegBases = @(
    "HKCU:\Software\Google\Chrome\NativeMessagingHosts",
    "HKCU:\Software\Microsoft\Edge\NativeMessagingHosts",
    "HKCU:\Software\Naver\Whale\NativeMessagingHosts"
)

if ($Uninstall) {
    foreach ($base in $RegBases) {
        $key = "$base\$HostName"
        if (Test-Path $key) { Remove-Item $key -Force; Write-Host "제거: $key" }
    }
    if (Test-Path $ManifestPath) { Remove-Item $ManifestPath -Force; Write-Host "제거: $ManifestPath" }
    Write-Host "언인스톨 완료."
    return
}

$ExePath = "$PSScriptRoot\chzzk-live-connector.exe"

if (-not (Test-Path $ExePath)) { Write-Error "exe 없음: $ExePath (스크립트와 같은 폴더에 둘 것)"; return }

$manifest = [ordered]@{
    name            = $HostName
    description     = "NLiveConnector Chrome Native Messaging API Host"
    path            = (Resolve-Path $ExePath).Path
    type            = "stdio"
    allowed_origins = @(
        "chrome-extension://ooadnieabchijkibjpeieeliohjidnjj/",
        "chrome-extension://jielicmbabjkjaeffodlffnaiiflnphp/",
        "chrome-extension://jedbgfnhnpbfcbplibkacnmiafbojobk/"
    )
}

$manifest | ConvertTo-Json -Depth 5 | Set-Content $ManifestPath -Encoding UTF8
Write-Host "manifest 생성: $ManifestPath"

foreach ($base in $RegBases) {
    $key = "$base\$HostName"
    New-Item -Path $key -Force | Out-Null
    Set-ItemProperty -Path $key -Name "(Default)" -Value $ManifestPath
    Write-Host "등록: $key"
}

Write-Host "완료. 브라우저 재시작 후 사용."
