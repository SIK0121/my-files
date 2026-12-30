/* 화면을 그리기 전에 지난번 화면 모드를 먼저 적용해 흰 화면이 번쩍이지 않게 합니다. */
{ const m = localStorage.getItem('mode'); if (m === 'light' || m === 'dark') document.documentElement.dataset.mode = m }
