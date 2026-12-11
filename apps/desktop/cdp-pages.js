// Drive the SpiderGit webview over CDP: click a sidebar route by its label, wait, capture a JPEG
// frame, and print them as JSON so the pixels can be measured off-box.
const port = process.env.SG_CDP_PORT || "9333";
const names = process.argv.slice(2);

async function main() {
  const list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  const page = list.find((t) => t.type === "page");
  if (!page) throw new Error("no page target");
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  let id = 0;
  const pending = new Map();
  const send = (method, params = {}) =>
    new Promise((resolve) => {
      const mid = ++id;
      pending.set(mid, resolve);
      ws.send(JSON.stringify({ id: mid, method, params }));
    });
  await new Promise((res, rej) => {
    ws.onopen = res;
    ws.onerror = rej;
  });
  ws.onmessage = (ev) => {
    const msg = JSON.parse(ev.data);
    if (msg.id && pending.has(msg.id)) {
      pending.get(msg.id)(msg);
      pending.delete(msg.id);
    }
  };

  const out = [];
  for (const name of names) {
    const click = await send("Runtime.evaluate", {
      expression: `(() => {
        const wanted = ${JSON.stringify(name)};
        const items = [...document.querySelectorAll('nav a, nav button, aside a, aside button')];
        const hit = items.find((n) => n.textContent.trim().replace(/\\d+$/, '').trim() === wanted);
        if (!hit) return 'missing';
        hit.click();
        return 'clicked';
      })()`,
      returnByValue: true,
    });
    const state = click.result && click.result.result ? click.result.result.value : "error";
    await new Promise((r) => setTimeout(r, 1500));
    const shot = await send("Page.captureScreenshot", { format: "jpeg", quality: 40 });
    out.push({
      name,
      state,
      data: shot.result && shot.result.data ? shot.result.data : "",
    });
  }
  console.log(JSON.stringify(out));
  ws.close();
}

main().catch((e) => {
  console.error("CDP error: " + e.message);
  process.exit(1);
});
