# #314 Mermaid 메모 실기기 확인

- 시험 ID는 `mermaid-workflow-314-final`이다. macOS 27.2.1 arm64, Node v24.21.0, pnpm 11.25.0, Rust 1.91.1, agent-desktop 1.4.0을 사용했다.
- 작업 루트는 `/Users/egoinglee/orca/workspaces/agent-gibbon/314-mermaid-notes`이고 HEAD는 `bb66d3860f8854673632e997727d642d37d0983b`다. 미커밋 구현을 포함한 최종 `npm run dev:build`가 성공했다.
- `npm run dev:info`의 ID는 `dev-4bc95fcb7322c363ab220e84`, 바이너리는 작업 루트의 `src-tauri/target/debug/jajan`, SHA-256은 `22b90acdcabaea15352d1f0072ad5fbf7213a243f6056d3f6e0626117f94ec60`이다.
- 기본 체크아웃의 AGENTS.override.md 원본을 확인하고 local.execution.lock을 flock으로 획득했다. 첫 실행에서 그림 높이 확보가 늦어 그림이 잘렸고, SVG 크기를 이미지 요소에 미리 지정한 뒤 재빌드했다. 중간 시험에서 다른 개발 앱의 동시 실행을 발견해 PID와 경로를 확인하고 정상 종료했다. 최종 시험은 Jajan 프로세스 0개에서 다시 시작했다.

| 확인 항목 | 판정 | 근거 |
|---|---|---|
| 스킬 예제 열기 | PASS | 예제 본문을 그대로 추출해 `./scripts/jajan-dev open --id mermaid-workflow-314-final --file -`로 전달했다. `inspect`의 ok, 인스턴스, ID, 원문 전체가 일치했다. |
| 창 출처와 표시 | PASS | PID 95298의 경로가 dev:info의 바이너리와 일치했다. 창 w-20959 제목 끝에서 메모 ID를 확인했다. agent-desktop으로 캡처하기 전후에 이 앱만 실행 중이었다. |
| 정리 | PASS | 시험 메모를 숨기고 시험 앱 종료 및 0개를 확인했다. 설치본 /Applications/Jajan.app/Contents/MacOS/jajan을 PID 95607로 복원한 뒤 잠금을 반환했다. |
| Windows·Intel·다른 다이어그램 문법·편집 저장 | NOT RUN | 이번 실기기 시나리오는 Apple Silicon Mac에서 예제 순서도를 여는 범위였다. |

![예제 메모 실기기 캡처](issue314-mermaid.png)

작업 흐름 메모에 작성, 검토, 완료 노드와 오른쪽 방향 화살표 두 개가 모두 보인다.
