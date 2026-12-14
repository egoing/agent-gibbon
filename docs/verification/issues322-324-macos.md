# 텍스트 메모 포인터 동작 · 2026-12-14

macOS 27.2.1 arm64, agent-desktop 1.4.0. 접근성 및 화면 기록 권한은 granted였다. 각 회차는 공통 local.execution.lock을 획득한 뒤 기존 Jajan을 정상 종료하고 실행 인스턴스 0개를 확인했다. 단일 개발 앱을 실행하고 이 워크트리의 `./scripts/jajan-dev inspect --id ptr324-lab`에서 ok, 인스턴스 및 합성 본문을 확인했다. 화면 조작에는 `agent-desktop --headed drag`와 `mouse-move`를 사용했다. 창은 PID와 메모 ID를 포함한 네이티브 제목으로 식별했다.

## 빌드와 실행 출처

- 워크트리 `/Users/egoinglee/orca/workspaces/agent-gibbon/메모-창-드래그-위치-유지와-텍스트-선택-및-자동-투명화-방지`
- 인스턴스 `dev-9f5fd7c967d2ec5b466b9acc`, 위 루트의 `src-tauri/target/debug/jajan`
- HEAD `0115f9a19c158cc887f25b05658b4a2915aae267`. pnpm 11.25.0으로 lockfile의 의존성을 설치한 뒤 수정 전·후 모두 `npm run dev:build` 성공.
- 수정 전 SHA-256 `2c32021e13a06f3f4f2e99e258309761fdfeecef0ba28faac1131c85fb756688`. 수정 후 미커밋 제품 변경 포함 SHA-256 `8c433ec3bbc6ef800980ae8b0782922cceee80fe58a70165eab929f958c675ce`.
- 수정 전 1차 PID 58820, 창 w-39383. 2차 PID 62123, 창 w-39652. 수정 후 PID 63292, 창 w-39801. 모두 창 제목 끝이 `— ptr324-lab`이며 본문은 `Pointer selection sample 324 alpha bravo charlie`였다.

## 실기기 결과

| 확인 항목 | 판정 | 재현 조건 및 결과 |
|---|---|---|
| #324 빠른 이동 | PASS | 툴바 빈 곳의 창 상대 좌표 (50, 11)에서 가로 200pt·세로 100pt를 85ms 동안 이동하고 즉시 놓았다. 화면 안쪽을 향해 이동했다. 창 원점과 놓은 위치의 차이는 수정 전 (55, 6), 수정 후 (50, 11)이었다. |
| #324 느린 이동 | PASS | 같은 거리·시작 위치에서 800ms로 이동했다. 수정 전 (51, 6), 수정 후 (50, 11)이었다. |
| #323 본문 선택·툴바 이동 | PASS | 본문을 80pt 드래그해 선택한 뒤 툴바에서 세 차례 이동했다. AXSelectedTextRange 길이가 수정 전 1 → 0 → 18 → 0으로 변했고, 수정 후에는 매번 시작 0·길이 1·선택 문자열 P를 유지했다. |
| #322 재배치 후 정지 | PASS | 새 텍스트 메모를 열어 기존 텍스트 메모가 재배치되는 동안 도착점 내부에 포인터를 놓고 4초 대기했다. 수정 전 ptr324-reflow-before는 hovered=true, opacity=0.5였고 수정 후 ptr324-reflow-after는 true, 1.0이었다. |
| #322 진입·이탈 | PASS | 수정 후 창 w-39831의 실제 CGWindowAlpha를 읽었다. 정지 1.0, 이탈 3.2초 후 0.5, 재진입 직후 1.0, 재이탈 3.2초 후 0.5였다. |

수정 전 두 회차와 수정 후 본시험을 마치고 설치본 `/Applications/Jajan.app/Contents/MacOS/jajan` 복원을 확인했다(각 PID 59388, 62781, 64127). Windows 및 디스플레이 사이를 가로지르는 이동은 시험하지 않았다. 이 기기의 원본 실행 정책에 따라 단위·정적·모의 브라우저 검사는 실행하지 않았다.

## 선택 범위 추가 확인

같은 수정 후 바이너리를 재시작하고 PID 66151·창 w-40104·메모 ptr324-lab에서 재확인했다. 새로 열린 메모의 첫 툴바 이동 직후 선택 길이는 0이었다. 본문을 125pt 드래그하자 시작 1·길이 47로 선택됐고, 툴바를 85ms 동안 가로 110pt·세로 35pt 이동한 뒤에도 시작·길이·선택 문자열이 일치했다. 마지막 시험 앱 종료 후 설치본 PID 66277을 확인하고 잠금을 반환했다.

![툴바 이동 후 텍스트 선택 상태](issues322-324/selection.png)

선택한 본문의 서식 메뉴가 이동 후에도 열려 있다. 정확한 선택 범위는 같은 창에서 읽은 AXSelectedTextRange로 확인했다.

## 본문 입력 커서와 마우스 이탈 · 2026-12-14 후속

수정 전 PID 8414, 창 w-42594에서 본문 클릭 후 마우스를 창 밖에 놓고 4초 기다렸다. 편집기의 접근성 상태는 focused였지만 CGWindowAlpha는 0.5였다. DOM 포커스 이벤트만 전달하는 첫 시도에서도 같은 관측값이 나와 해당 시도를 되돌렸다. 접근성의 편집기 focused 표시는 다른 메모가 활성화된 뒤에도 남을 수 있어 최종 시험에서는 대상 창의 키보드 포커스와 네이티브 알파를 직접 읽었다.

최종 빌드는 위 워크트리와 HEAD에서 미커밋 제품 변경을 포함해 `npm run dev:build` 성공(7.52초), SHA-256 `3121b03a69a3da02edbb01bfc43a957201ad43ae8d43cf4c2257d68365870126`이다. 공통 잠금 아래 PID 10831, 창 w-42894의 ptr324-lab을 확인했다. agent-desktop으로 대상 창에 포커스를 주고 본문을 클릭한 뒤 포인터를 창 밖에 뒀다. 4초 뒤 focused=true, hovered=false, CGWindowAlpha=1이었다. 두 번째 메모의 본문으로 입력 포커스를 옮긴 뒤 4초 후 첫 창은 focused=false, hovered=false, CGWindowAlpha=0.5였다. Windows는 미검증이다.
