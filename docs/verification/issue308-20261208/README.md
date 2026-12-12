# #308 개인정보 설정 자동 저장 실기기 기록

2026-12-08 작업 Mac(macOS 27.2.1 arm64)에서 여섯 기준을 모두 확인했다. 이슈의 이전 패치는 적용하지 않았다. PR #311의 병합 커밋 1439f6f7daeeff04f74d5257e3f4818d48e5d706을 포함한 원격 main과 시험 HEAD는 bb66d3860f8854673632e997727d642d37d0983b였다.

- Job은 issue308-f699, 루트는 /Users/egoinglee/orca/workspaces/agent-gibbon/308-privacy-autosave-review, 인스턴스는 dev-f6995c85b7e5784bd3275c9a다. 시험 바이너리는 이 루트의 src-tauri/target/debug/jajan이며 SHA-256은 18a57c839607ea8a7757f8ca5c14f391acfab6014fd7a21eb2bd2573a31f0ef5다.
- pnpm install --frozen-lockfile 후 npm run dev:build를 실행했다. 실기기용 빌드는 합성 DSN으로 127.0.0.1:49308만 가리키며 제품 소스 변경이 없다. 최초 설치를 강제하는 JAJAN_REQUIRE_TERMS=1과 로컬 수신용 JAJAN_DIAGNOSTICS=1을 사용했다. 새 개발 인스턴스에만 약관 수락·공유 해제 상태의 합성 파일을 준비했다.
- 공통 파일 배타 잠금 대기 299초. agent-desktop 1.4.0 접근성·화면 기록 권한 확인 후 설치 앱 PID 6035를 정상 종료하고 앱 0개를 확인했다. 개발 CLI inspect 결과는 ok=true, 기대 인스턴스와 일치, 메모 review308-f699의 본문 ISSUE308-F699였다. 관리 창 PID 및 경로와 각 세션의 inspect 결과를 대조했다.
- 철회 전 같은 프로세스에서 diagnostics-probe 성공 및 로컬 HTTP POST 누계 29건을 확인했다. 해제 저장 후 sharing_allowed=false, 같은 probe는 Sentry diagnostics are disabled를 반환했다. 마지막 수신으로부터 9.87초 시점과 재실행 후까지 누계 29건이었다. 수신기는 요청 내용을 기록하지 않았다.
- 정리 시 합성 동의 파일을 제거하고 개발 앱 0개를 확인했다. 배포판 /Applications/Jajan.app/Contents/MacOS/jajan 복원 PID 7951을 확인한 뒤 잠금을 반환했다. 설치 앱의 동의 파일은 시험에 사용하지 않았다.

## 실행 순서와 화면

![설정](02-settings.png)

개인정보 및 진단 설정에는 공유 체크박스와 문서 열기 버튼이 있고 변경 사항 저장 버튼은 없다. PID 6216, 관리 창 w-21344.

![체크](03-on.png)

체크 직후 같은 관리 창에서 체크값 1과 consent.json의 sharing=true를 확인했다.

![체크 재실행](04-restart-on.png)

PID 7067, 관리 창 w-21368에서 재실행 후 설정을 열어 체크값 1과 디스크 true를 확인했다.

![해제](05-off.png)

같은 설정에서 해제한 직후 체크값 0, 디스크 false, onboarding_required=false를 확인했다.

![저장 실패](06-error.png)

시험 파일의 상위 디렉터리만 0500으로 바꾼 뒤 체크하자 체크값이 디스크의 false로 돌아가고 ‘개인정보 설정을 저장하지 못했습니다.’가 표시됐다. 원래 디렉터리 권한을 복원했다.

![해제 재실행](07-restart-off.png)

PID 7543, 관리 창 w-21402에서 재실행 후 해제 상태와 디스크 false를 확인했다.

![최초 화면 대조](08-first-run.png)

합성 동의 파일 제거 후에만 새 실행에서 최초 설치 화면과 기본 해제된 진단 선택이 나타났다. PID 7799, 관리 창 w-21424.

## 12월 12일 실기기 재검토

같은 워크트리·HEAD·인스턴스로 진단용 개발 빌드를 다시 만들었다. 제품 소스 변경은 없으며 이번 시험 바이너리의 SHA-256은 c13756852adba99a1e986a37e8b560143e55918f9af228406242df8f5f1bc645다. 공통 잠금을 얻은 뒤 앱 0개를 확인했다. agent-desktop에서 개발 앱 PID 30119의 관리 창 w-31452를 식별하고, 개발 CLI inspect로 인스턴스와 합성 메모 표식을 확인했다.

![저장 실패 재검토](review-failure.png)

공유를 켜려는 쓰기가 실패하자 체크박스가 해제되고 ‘공유하지 않음’과 ‘개인정보 설정을 저장하지 못했습니다.’가 같은 창에 표시됐다. 디스크 값도 false였다.

쓰기 권한 복원 후 같은 창에서 공유를 켜자 진단 probe가 성공했다. 다시 해제하여 디스크 false와 SDK 비활성 상태를 확인한 후 같은 probe를 실행하자 ‘Sentry diagnostics are disabled’가 반환됐다. 로컬 HTTP 수신 누계는 철회 저장 직후 8건, 10초 뒤에도 8건이었다. 시험 앱을 정상 종료하고 합성 동의 파일을 제거했다. 설치 배포판 PID 31907의 경로를 확인한 뒤 공통 잠금을 반환했다.
