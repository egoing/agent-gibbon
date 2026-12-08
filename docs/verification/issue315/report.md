# #315 캡처 창 확대 검증

300×100 논리 px를 캡처한 뒤 우하단 모서리를 끌었다. 두 빌드에서 선택 좌표 (240,244)~(540,344)와 드래그 변위 (+150,+61), (−150,−61), (+150,+61)를 동일하게 사용했다. 첫 확대에서 447×182 창의 이미지 영역은 447×160이지만 원본 비율로 그린 이미지는 447×149이다. 가운데 정렬하면 위쪽 5.5 논리 px가 비어 Retina 2배 화면에 11 물리 px의 틈이 생긴다. 이미지를 툴바 쪽에 정렬하면 여분은 반대쪽에 남는다.

## 실행 출처

- 작업 루트 `/Users/egoinglee/orca/workspaces/agent-gibbon/315-capture-toolbar-gap`, HEAD `bb66d3860f8854673632e997727d642d37d0983b`, 인스턴스 `dev-4f0d197a28c7d322d59f4796`. 바이너리는 작업 루트의 `src-tauri/target/debug/jajan`.
- macOS 27.2.1 arm64, Node 24.21.0, pnpm 11.25.0, Rust 1.91.1, agent-desktop 1.4.0. 접근성 및 화면 기록 granted.
- 수정 전 PID 21276, 창 w-21624, image-1796742482007468000, 바이너리 SHA-256 `4268024fd69992314b7666429db9c8672108c306053c996c89b3d8e9dfa65574`.
- 수정 후 PID 22751, 창 w-21702, image-1796742530436875000, 바이너리 SHA-256 `595360489d8194d0f3f14e79069668a3356e7a0974e9e7451f3f6ef8bf50648a`. 미커밋 CSS를 포함해 `npm run dev:build` 성공.
- 매 시험 직전 원본 override를 읽고 공통 local.execution.lock을 배타 획득했다. 설치 앱 정상 종료 및 앱 0개 확인 후 워크트리 앱 하나를 시작했다. `./scripts/jajan-dev inspect --id issue315-source`로 인스턴스와 본문을 대조했고 각 이미지 ID도 inspect했다. 실제 실행 경로·PID와 list-windows의 제목을 연결했다.
- 첫 준비에서 focus-window가 TIMEOUT을 반환하여 앱을 정리하고 배포판을 복원했다. 다음 시험에서는 전역 단축키로 직접 캡처를 시작했다. agent-desktop의 headed press·drag, list-windows, screenshot --window-id를 사용했다. 각 시험 뒤 개발 앱을 정상 종료하고 배포판 경로를 확인한 뒤 잠금을 반환했다. 최종 배포판 PID 23039.
- 판독 영역은 창 PNG의 가로 중앙, y=76~104 물리 px다. 툴바와 불투명 콘텐츠 사이에서 알파 128 미만인 행을 세었다. PNG는 경계만 잘라 원래 배율과 알파를 보존했다. 하단 툴바와 Windows는 실기기 미검증이다.

## 수정 전

![before 캡처 직후](before-0.png)

캡처 직후 직후 300×122 논리 px 창에서 경계의 투명 띠는 0 물리 px였다.

![before 확대](before-1.png)

확대 직후 447×182 논리 px 창에서 경계의 투명 띠는 9 물리 px였다.

![before 축소](before-2.png)

축소 직후 295×120 논리 px 창에서 경계의 투명 띠는 0 물리 px였다.

![before 재확대](before-3.png)

재확대 직후 442×180 논리 px 창에서 경계의 투명 띠는 9 물리 px였다.

## 수정 후

![after 캡처 직후](after-0.png)

캡처 직후 직후 300×122 논리 px 창에서 경계의 투명 띠는 0 물리 px였다.

![after 확대](after-1.png)

확대 직후 447×182 논리 px 창에서 경계의 투명 띠는 0 물리 px였다.

![after 축소](after-2.png)

축소 직후 295×120 논리 px 창에서 경계의 투명 띠는 0 물리 px였다.

![after 재확대](after-3.png)

재확대 직후 442×180 논리 px 창에서 경계의 투명 띠는 0 물리 px였다.
