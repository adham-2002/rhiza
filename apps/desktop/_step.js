(async () => {
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const byText = (sel, text) =>
    [...document.querySelectorAll(sel)].find((n) => n.textContent.trim().startsWith(text));
  // Providers page
  const nav = byText('nav a, nav button, aside a, aside button', 'Providers');
  if (nav) nav.click();
  await sleep(1200);
  // GitHub username field, set the React-controlled value properly
  const input = [...document.querySelectorAll('input')].find((i) =>
    (i.placeholder || '').includes('adham-2002'),
  );
  if (!input) return 'no username field';
  const setter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
  setter.call(input, 'adham-2002');
  input.dispatchEvent(new Event('input', { bubbles: true }));
  await sleep(300);
  const look = byText('button', 'Look up');
  if (!look) return 'no lookup button';
  look.click();
  await sleep(7000);
  const rows = [...document.querySelectorAll('table tbody tr')].map((tr) => tr.innerText.split('\n')[0]);
  return JSON.stringify({ rows: rows.slice(0, 8), count: rows.length });
})()