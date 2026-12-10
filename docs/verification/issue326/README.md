# 속독 스킬 Mac 시험

작업 326 · Mac arm64 · HEAD b2a84a5c36030978d3e910bee4ba05e6878823d8 및 미커밋 변경. 작업 루트는 /Users/egoinglee/orca/workspaces/agent-gibbon/speed-read-default-skill, 바이너리는 그 아래 src-tauri/target/debug/jajan이다. npm run dev:build 성공, SHA-256 007b9ac15107a9209883ce8f53863dacd88589ec9e8f0fb5929c0d3c4896cc27.

원본 실행 정책 확인 후 local.execution.lock 획득. 설치 앱 PID 41788 정상 종료 및 앱 0개 확인. 개발 CLI inspect --id issue326-proof 결과 ok=true, 본문 issue326-proof, instance=dev-87940a9205d72c1d76585ef2. 템플릿 예시를 loopback HTTP로 제공하고 개발 CLI web --id web-issue326 --url http://127.0.0.1:58162/ 실행. 개발 바이너리 PID 50575에 속한 창 w-30065의 네이티브 제목에서 web-issue326 확인. agent-desktop으로 다음 순서대로 클릭하고 접근성 트리와 창 캡처를 확인했다.

![절 펼침](1.png)

모두 펼치기를 누르면 운영 시간과 모두 접기 버튼이 보인다.

![첫 단계](2.png)

단계별 읽기를 누르면 1 / 3과 결론 한 문장이 보인다.

![둘째 단계](3.png)

+로 2 / 3이 되면 ‘다음 달부터’가 새 구절로 표시된다.

![원문](4.png)

+로 3 / 3에 도달하면 운영 시간을 포함한 예시 원문 전체가 보인다.

![복귀](5.png)

−로 돌아오면 2 / 3의 문장이 복원된다.

설정 진입용 컨텍스트 메뉴 열기는 headless 정책으로 차단됐다. 설치 스위치·대상 파일 복사·해제 GUI는 미검증이다. 시험 앱과 HTTP 서버를 종료했고 설치 앱 복원(PID 54961, /Applications/Jajan.app/Contents/MacOS/jajan) 확인 후 잠금을 반환했다.
