(async () => {
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  // Tick the checkbox for two named repos: one already on disk, one that is not.
  const want = ['pc-remote', 'open-instinct', 'arabic-humanizer'];
  const boxes = [];
  for (const tr of document.querySelectorAll('table tbody tr')) {
    const name = tr.innerText.split('\n')[0].trim();
    if (want.some((w) => name.startsWith(w))) {
      const box = tr.querySelector('input[type=checkbox]');
      if (box && !box.checked) {
        box.click();
        boxes.push(name);
      }
    }
  }
  await sleep(400);
  const review = [...document.querySelectorAll('button')].find((b) =>
    b.textContent.trim().startsWith('Review'),
  );
  if (!review) return JSON.stringify({ selected: boxes, error: 'no review button' });
  const label = review.textContent.trim();
  review.click();
  await sleep(2500);
  const panel = document.querySelector('[aria-label="Repository health minimap"]');
  const rows = [...document.querySelectorAll('li')]
    .map((li) => li.innerText.replace(/\n/g, ' | ').trim())
    .filter((t) => t.includes('adham-2002/'))
    .slice(0, 6);
  return JSON.stringify({ selected: boxes, button: label, reviewRows: rows });
})()
