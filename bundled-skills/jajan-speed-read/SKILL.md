---
name: jajan-speed-read
description: 긴 글을 속독하거나 요지를 단계별로 펼쳐 읽고 싶을 때 단계별 읽기 HTML을 짜잔 웹창에 연다.
---

# 짜잔 속독

원문 전체를 확보하고 아래 HTML에서 제목과 template 요소를 문서에 맞게 교체한다.

- 첫 단계는 전체 글의 핵심 한 문장이다. 에이전트가 글의 길이·정보 밀도·구조를 보고 중간 단계 수와 단계마다 읽을 문장 수를 함께 정한다. 한 번에 이해할 만한 정보 묶음을 기준으로 1문장에서 3문장이나 5문장으로 바로 넓힐 수 있다. 예시 숫자를 고정값으로 쓰거나 매번 한 문장씩 늘리지 않는다. 짧은 글은 요약에서 원문으로 바로 이동해도 된다. 각 template의 data-label에는 실제 분량(예: 3문장)을, 마지막에는 원문을 적는다. +를 누를 때마다 같은 글 전체를 더 구체적으로 재서술하고 −는 직전 단계를 복원한다.
- 원문까지 초안을 만든 뒤 이웃한 두 단계를 차례로 비교한다. 한 번의 +에서 여러 주제가 처음 등장하거나 읽을 분량이 갑자기 커지면 그 사이에 중간 재서술을 넣는다. 특히 원문 직전에는 주요 주장·조건·근거와 표의 요지를 이미 읽도록 하고, 마지막에는 정확한 표현과 세부 값이 주로 남게 한다. 추가한 단계도 앞뒤 단계와 다시 비교한다.
- 직전 단계와 의미를 비교한다. 표현이나 어순만 바뀐 구절은 회색으로 유지하고 새로 밝혀진 구절만 span.new로 표시한다. 처음에는 한 문장 전체가 새 정보다.
- 마지막 단계에는 원문 전체의 내용과 순서를 보존한다. 마크다운 원문은 GFM을 지원하는 렌더러로 HTML로 변환해 제목, 문단, 목록, 표, 인용, 링크, 코드 블록이 문서로 보이게 한다. 코드 안의 기호와 공백은 원문 그대로 둔다. 원문에 삽입된 HTML은 텍스트로 처리하고 링크는 안전한 주소만 허용한다. 상대 링크는 원문 위치를 기준으로 해석한다.
- 마지막 단계의 새 구절은 변환한 문서의 텍스트 노드 안에서 표시한다. 강조를 제거한 결과를 원문 렌더링과 대조해 문서 구조와 내용이 보존되는지 확인한다. 일반 텍스트는 HTML 이스케이프하고 줄바꿈과 공백을 보존한다.

```html
<!doctype html>
<html lang="ko"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>도서관 이용 안내</title>
<style>
body{max-width:44rem;margin:auto;padding:1.25rem;color:#202124;background:white;font:0.9375rem/1.7 system-ui,sans-serif;overflow-wrap:anywhere}
button{font:inherit;padding:.2em .65em;cursor:pointer}button:disabled{cursor:default}
nav{display:flex;align-items:center;gap:.6rem}article{color:#62666a;overflow-x:auto}
.new{color:#17202a;font-weight:650}pre{overflow:auto;padding:.75rem;background:#f4f5f6}table{border-collapse:collapse}td,th{padding:.35rem .55rem;border:1px solid #ccc;text-align:start}
</style>
<h1>도서관 이용 안내</h1>
<nav aria-label="읽기 단계"><button id="minus" aria-label="이전 단계">−</button><output id="count"></output><button id="plus" aria-label="다음 단계">+</button></nav>
<article id="passage" aria-live="polite"></article>
<template data-label="1문장"><p><span class="new">도서관이 토요일에도 문을 연다.</span></p></template>
<template data-label="3문장"><p>도서관을 <span class="new">다음 달부터</span> 토요일에도 이용할 수 있다. <span class="new">운영 시간은 오전 10시부터 오후 4시까지다.</span> <span class="new">열람과 대출이 모두 가능하다.</span></p></template>
<template data-label="원문"><p>다음 달부터 도서관은 토요일 오전 10시부터 오후 4시까지 문을 엽니다. <span class="new">2층 자료실에서</span> 열람할 수 있습니다. 대출은 <span class="new">1층 안내 데스크에서 회원증을 제시해 주세요.</span></p></template>
<script>
const stages = [...document.querySelectorAll('template')];
const minus = document.getElementById('minus');
const plus = document.getElementById('plus');
let stage = 0;
function render(index) {
  stage = index;
  document.getElementById('passage').replaceChildren(stages[index].content.cloneNode(true));
  document.getElementById('count').textContent = stages[index].dataset.label;
  minus.disabled = index === 0;
  plus.disabled = index === stages.length - 1;
}
minus.onclick = () => render(stage - 1);
plus.onclick = () => render(stage + 1);
render(0);
</script></html>
```

## 짜잔 웹창에서 열기

전용 임시 폴더에 완성된 HTML만 index.html로 저장한다. 그 폴더만 loopback HTTP로 제공한다. 아래 서버는 별도 터미널에서 유지하고, 포트가 사용 중이면 빈 포트로 양쪽 명령을 맞춘다.

```sh
python3 -m http.server 8765 --bind 127.0.0.1 --directory "$READER_DIR"
```

설치된 macOS 앱의 예시는 다음과 같다. 문서별로 고유한 web- ID를 쓰고 Windows에서는 설치된 jajan.exe로 같은 인수를 전달한다.

```sh
"/Applications/Jajan.app/Contents/MacOS/jajan" web --id web-speed-read-library --url http://127.0.0.1:8765/
```

워크트리에서는 같은 인수를 해당 루트의 ./scripts/jajan-dev 에 전달한다. inspect --id 로 결과를 확인한다. close --id 는 창을 숨긴다. 읽기가 끝나면 직접 시작한 서버를 종료한다.
