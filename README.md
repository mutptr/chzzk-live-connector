# chzzk-live-connector

치지직 그리드(P2P) 재생에 필요한 NLiveConnector를 대신하는 비공식 프로그램입니다.
P2P 업로드 없이 CDN에서 영상을 직접 받아옵니다.

## 빌드

> Windows에서만 동작합니다.

```bash
cargo build --release
```

## 사용

`chzzk-live-connector.exe`와 `chzzk-live-setup.exe`를 같은 폴더에 두고, `chzzk-live-setup.exe`를 실행해서 켜면 됩니다. 켠 다음에는 브라우저를 재시작해 주세요.

Chrome, Edge, Whale은 native messaging으로, Firefox는 로컬 서버(36528, 17080 포트)로 연결됩니다.

자동 실행은 아직 없어서 재부팅 후에는 setup을 한 번 열어야 합니다. 기존 NLiveConnector가 실행 중이면 포트가 겹쳐서 동작하지 않으니 먼저 종료해 주세요.

## 라이선스

[MIT](LICENSE)
