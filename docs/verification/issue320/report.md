# 외부 본문 변경과 실행 취소 이력 실기기 검증

2026-12-14에 [이슈 #320](https://github.com/egoing/agent-gibbon/issues/320)의 최신 본문을 기준으로 macOS 27.2.1 arm64에서 시험했다. 백엔드의 저장 내용은 개발 CLI의 `inspect`와 메모별 `index.md`, 편집 중인 내용은 `agent-desktop`의 대상 창 접근성 트리와 캡처로 대조했다.

## 실행 출처

- 워크트리 `/Users/egoinglee/orca/workspaces/agent-gibbon/issue-320-external-undo`
- HEAD `0115f9a19c158cc887f25b05658b4a2915aae267`, 인스턴스 `dev-e1d8858e2522b02dbd7cb43b`
- 개발 바이너리 `src-tauri/target/debug/jajan`. Node 24.21.0, pnpm 11.25.0, rustc 1.91.1, agent-desktop 1.4.0.
- 각 시험에서 호스트 원본 지침을 확인하고 공통 파일의 OS 배타 잠금을 취득했다. 설치·개발 프로세스를 경로로 식별해 종료하고 0개를 확인한 뒤 개발 앱 하나를 실행했다. 각 메모의 `inspect` 응답에서 인스턴스 ID와 초기 본문 A를 확인하고, 네이티브 창 제목의 메모 ID와 창 소유 PID의 바이너리 경로를 대조했다.
- 빌드는 `npm run dev:build`, 재현 순서는 `./scripts/jajan-dev open --id <시험ID> --markdown A` → 본문 포커스와 AB 입력 → `update --markdown C --change-mode diff` → 같은 메모의 `index.md` 본문을 D로 저장하는 순서다.
- 수정 전 첫 실행에서는 파일 D를 읽지 못하는 증상을 관측했다. 포커스가 확인된 본문에 AB를 입력하는 절차로 원래 제품 소스를 다시 빌드해 비교했다. 이 비교 실행의 메모는 `lab320-64867`, PID는 `65352`, 창은 `w-39990`, 바이너리 SHA-256은 `14214fadd3d8f4a84ef90f408e17fc8632dca14fe06f30dee46260ab1dd1950a`였다.

- 최종 개발 빌드는 같은 HEAD 위의 미커밋 제품 변경을 포함한다. 빌드 종료 코드 0, 바이너리 SHA-256은 `1b2256309c205319bc1bb526774445cfb2db02206a51ad560d4c9a934ee562e1`이다. 대표 실행의 메모는 `lab320-89476`, PID는 `89552`, 창은 `w-41018`이다.

## 실기기 화면

![수정 전 충돌 경고](baseline.png)
<small>수정 전에는 미저장 AB와 충돌 경고가 남았고 ×를 누른 뒤에도 CLI가 visible=true를 반환했다. 이 실행에서는 복구 버튼 두 개가 표시됐다.</small>

![수정 후 CLI 본문 C](validated-C.png)
<small>CLI diff 갱신 뒤 편집기가 최신 본문 C를 표시한다. 취소선 A는 삭제된 줄의 비교 표시다.</small>

![같은 파일을 직접 저장한 뒤 D](validated-D.png)
<small>같은 메모의 index.md에 D를 직접 저장한 뒤 편집기가 D를 표시한다.</small>

![두 번 실행 취소한 뒤 AB](validated-history-1.png)
<small>⌘Z 두 번으로 CLI 갱신 직전의 미저장 AB가 돌아왔고 자동 저장이 완료됐다.</small>

![다시 실행한 뒤 D](validated-history-5.png)
<small>⇧⌘Z 세 번 뒤에 D와 저장 완료 안내가 표시됐다.</small>

## 검증 결과

| 확인 항목 | 판정 | 관측값 |
|---|---|---|
| 수정 전 재현 | PASS | AB 입력 직후 CLI 갱신에서 충돌 경고, 파일 D 저장 뒤에도 inspect 본문 C, × 클릭 뒤 visible=true. 최초 제보의 빈 버튼 목록은 이 실행에서 재현되지 않았다. |
| 미저장 AB에서 시작한 실행 취소·다시 실행 | PASS | CLI C는 revision 2였다. 파일 D로 교체한 뒤 ⌘Z에서 C → AB → A, ⇧⌘Z에서 AB → C → D를 차례로 읽었다. 각 단계에서 600ms 자동 저장 뒤 CLI를 조회했다. 일반 문단을 편집기로 저장하면 Markdown 직렬화가 끝에 줄바꿈을 붙였다. |
| 일반 저장·원자 교체 | PASS | 직접 저장한 D는 창과 inspect에서 확인했다. 임시 파일을 index.md로 rename한 뒤 revision 10의 E를 확인했다. 파일 헤더의 이전 revision은 그대로였다. |
| 대기·진행 중 자동 저장 | PASS | AB를 입력한 뒤 디스크가 A인 상태에서 CLI가 C를 revision 2로 기록했다. 별도 시험에서는 저장 임시 파일 생성을 관측한 직후 외부 파일로 원자 교체했다. 최종 본문은 revision 23의 `disk-wins`였다. |
| 연속 갱신·중복·자체 저장 반복 | PASS | E를 제목·색상과 함께 재전송하고 F, G를 연속 갱신했다. 실행 취소로 F → E → D, 다시 실행으로 E → F → G를 확인했다. G의 revision은 유휴 관측 전후 13으로 유지됐다. |
| 한글 조합 | PASS | Apple 두벌식에서 실제 개발 창에 r, k를 보냈다. 첫 자모에서 Feedback이 ‘입력 중…’이고 저장된 본문은 G인 동안 CLI로 IME-C를 보냈다. 이후 IME-C가 표시됐다. ⌘Z 한 번에 G가, 한 번 더 누르면 G가 저장됐다. 중간 자모 ㄱ은 별도 저장·실행 취소 단계로 남지 않았다. 별도 메모 lab320-1674(PID 1729, w-42191)에서는 A가를 복구한 직후 커서를 옮기지 않고 !를 입력했고 화면과 디스크 모두 A가!였다. |
| 읽기 오류·복구 | PASS | 시험 파일에 유효하지 않은 UTF-8을 넣자 ‘메모 읽기 실패’가 반환됐다. 정상 바이트를 복원하자 같은 revision 23과 본문을 다시 읽었다. |
| 쓰기 오류·복구 | PASS | 시험 메모 디렉터리만 읽기 전용으로 바꾸자 ‘메모 저장 실패: Permission denied’가 반환됐다. 권한 복원 후 G가 revision 24로 저장됐다. |

수정 중 두벌식 첫 시험에서는 WebKit이 조합 이벤트 없이 ㄱ과 가를 차례로 일반 문자 교체로 전달했다. 당시 디스크에 중간 본문까지 저장됐다. 최종 구현은 이 경로에서도 다음 입력이 음절을 완성할 수 있는 동안 저장·외부 교체를 미룬다. 이 표의 한글 판정은 macOS Apple 두벌식과 agent-desktop의 네이티브 키 전달 범위다.

### 자동 저장 이후와 연결 파일

같은 최종 바이너리에서 `lab320-94743`(PID 94798, 창 w-41202)으로 AB의 자동 저장을 기다린 뒤 같은 순서를 반복했다.

| 확인 항목 | 판정 | 관측값 |
|---|---|---|
| 자동 저장된 AB에서 시작한 이력 | PASS | CLI 갱신 직전 디스크 AB, 이후 ⌘Z 세 번 C → AB → A, ⇧⌘Z 세 번 AB → C → D. |
| 연속 키 입력과 저장 대기 | PASS | 별도의 대기 없이 실행 취소 세 번과 다시 실행 세 번을 보냈다. 각 키 직후 디스크는 D였고 마지막 800ms 대기 후에도 편집기 저장 결과는 D였다. |
| 메타데이터만 변경 | PASS | 미저장 `metadata draft`가 있는 상태에서 제목·상태를 바꿨다. 갱신 응답의 본문은 D였고 이어진 자동 저장 후 편집기와 디스크가 모두 `metadata draft`였다. ⌘Z 한 번에 D가 돌아왔다. |
| 연결한 원본 보호 | PASS | `--file` 원본을 별도 편집하고 메모에서 저장을 시도했다. 원본은 `source-edited-externally`를 유지했고 메모 저장값은 `linked-base`였다. Feedback에 실제 원본 충돌과 ‘변경 취소’·‘다시 저장’이 표시됐다. |

### 닫기와 숨김

각 경우 별도 메모를 A로 열고 미저장 AB 다음에 CLI 또는 디스크에서 C를 넣었다. 아래 판정은 수정 후 충돌 안내가 없고 숨김 직후와 다음 백그라운드 갱신 뒤 모두 `visible=false`인 경우다.

| 갱신 | 조작 | 판정 | 메모 ID · PID · 네이티브 창 |
|---|---|---|---|
| CLI | × | PASS | matrix320-92359-cli-cross · 92411 · w-41134 |
| CLI | Esc | PASS | escape320-95949-cli-esc · 96001 · w-41306 |
| CLI | CLI close | PASS | matrix320-92359-cli-cli · 92411 · w-41153 |
| index.md | × | PASS | matrix320-92359-disk-cross · 92411 · w-41155 |
| index.md | Esc | PASS | escape320-95949-disk-esc · 96001 · w-41347 |
| index.md | CLI close | PASS | matrix320-92359-disk-cli · 92411 · w-41159 |

첫 Esc 시험에서 본문의 접근성 포커스만 있었을 때 agent-desktop이 키를 전달하지 못했다. 네이티브 창 포커스를 확인한 재시험 결과를 표에 사용했다. Esc로 숨긴 메모를 다시 열어 ×를 누르는 추가 시험에서는 주 화면의 버튼 위치 위에 다른 프로세스의 창이 겹쳐 있었다. 가림이 없는 화면으로 검증 메모만 옮기고 버튼 위치의 맨 앞 창 소유 PID를 확인한 뒤 물리 클릭했다. reopen320-2502-cli-cross(PID 2554, w-42298)는 클릭 직후와 다음 갱신 뒤 모두 visible=false였다.

## 검증 범위와 실행

- 디스크 변경은 스냅샷 조회와 저장 직전 파일 상태 대조에서 읽는다. 파일이 다음 읽기 전에 여러 번 덮어써지면 마지막으로 읽힌 본문을 반영한다. 읽기 전에 사라진 중간 파일 버전의 이력을 보장하지 않는다.
- 로컬 호스트 지침에 따라 사용자 시나리오는 macOS 실기기에서만 시험했다. Windows·Intel Mac·다른 입력기·관리창 편집의 별도 E2E, 단위·통합 테스트, 린트 및 모의 브라우저 검사는 실행하지 않았다.
- 마지막 시험에서 PID 2554의 개발 앱을 종료하고, 설치 배포판 `/Applications/Jajan.app/Contents/MacOS/jajan`이 PID 3292로 실행된 것을 확인한 뒤 공통 잠금을 반환했다.
- 빌드와 시험에 사용한 변경은 워크트리에 미커밋 상태로 있다. 시험 개발 프로세스를 종료한 상태이므로 아래 명령으로 이 빌드를 새로 시작할 수 있다.

```sh
cd /Users/egoinglee/orca/workspaces/agent-gibbon/issue-320-external-undo
./scripts/agent-gibbon-dev open
```
