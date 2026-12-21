(() => {
  const prose = document.querySelector('article.post .prose');
  if (!prose) return;
  const en = document.documentElement.lang === 'en';

  for (const code of prose.querySelectorAll('pre:not([lang="mermaid" i]) > code')) {
    if (!navigator.clipboard?.writeText) break;
    const pre = code.parentElement;
    const block = document.createElement('div');
    block.className = 'code-block';
    const copy = document.createElement('button');
    copy.type = 'button';
    copy.setAttribute('aria-live', 'polite');
    const label = en ? 'Copy' : '複製';
    copy.textContent = label;
    let timer;
    copy.onclick = async () => {
      clearTimeout(timer);
      try {
        await navigator.clipboard.writeText(code.textContent);
        copy.textContent = en ? 'Copied' : '已複製';
      } catch {
        copy.textContent = en ? 'Copy failed' : '複製失敗';
      }
      timer = setTimeout(() => { copy.textContent = label; }, 1800);
    };
    pre.replaceWith(block);
    block.append(copy, pre);
  }

  if (!window.HTMLDialogElement) return;
  const images = prose.querySelectorAll('img:not(a *, button *, pre *)');
  if (!images.length) return;
  const viewer = document.createElement('dialog');
  viewer.className = 'image-viewer';
  viewer.setAttribute('aria-label', en ? 'Image viewer' : '圖片檢視');
  const close = document.createElement('button');
  close.type = 'button';
  close.textContent = en ? 'Close ×' : '關閉 ×';
  const zoom = document.createElement('button');
  zoom.type = 'button';
  const preview = new Image();
  zoom.append(preview);
  viewer.append(close, zoom);
  document.body.append(viewer);
  close.onclick = () => viewer.close();
  viewer.onclick = event => { if (event.target === viewer) viewer.close(); };
  function setZoom(active) {
    zoom.classList.toggle('zoomed', active);
    zoom.setAttribute('aria-label', active ? (en ? 'Fit image' : '符合視窗') : (en ? 'Zoom in' : '放大'));
    viewer.scrollTo(0, 0);
  }
  zoom.onclick = () => setZoom(!zoom.classList.contains('zoomed'));
  for (const image of images) {
    const open = document.createElement('button');
    open.type = 'button';
    open.className = 'image-open';
    open.setAttribute('aria-label', (en ? 'Enlarge image ' : '放大圖片 ') + image.alt);
    image.replaceWith(open);
    open.append(image);
    open.onclick = () => {
      preview.src = image.currentSrc || image.src;
      preview.alt = image.alt;
      viewer.showModal();
      setZoom(false);
    };
  }
})();
