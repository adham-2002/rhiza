// Capture the Dashboard with each strip variant, cropped to the top of the page.
// Writes JPEGs next to the script's output dir and prints only names and sizes.
const fs = require("node:fs");
const path = require("node:path");
const port = process.env.SG_CDP_PORT || "9333";
const outDir = process.argv[2] || "C:\\Users\\dell\\Downloads\\_strip";
const count = Number(process.argv[3] || 10);

async function main() {
  fs.mkdirSync(outDir, { recursive: true });
  const list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  const page = list.find((t) => t.type === "page");
  if (!page) throw new Error("no page target");
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  let id = 0;
  const pending = new Map();
  const send = (m, p = {}) =>
    new Promise((resolve) => {
      const mid = ++id;
      pending.set(mid, resolve);
      ws.send(JSON.stringify({ id: mid, method: m, params: p }));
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

  const href = await send("Runtime.evaluate", { expression: "location.href", returnByValue: true });
  const base = href.result.result.value.split("?")[0];
  const results = [];
  for (let n = 1; n <= count; n += 1) {
    await send("Page.navigate", { url: `${base}?strip=${n}` });
    await new Promise((r) => setTimeout(r, 3500));
    const probe = await send("Runtime.evaluate", {
      expression:
        "(() => { const p = document.querySelector('section.border-dashed'); return p ? p.innerText.slice(0, 60) : 'MISSING'; })()",
      returnByValue: true,
    });
    const shot = await send("Page.captureScreenshot", {
      format: "jpeg",
      quality: 62,
      clip: { x: 0, y: 0, width: 1440, height: 430, scale: 1 },
    });
    const file = path.join(outDir, `strip-${n}.jpg`);
    if (shot.result && shot.result.data) {
      fs.writeFileSync(file, Buffer.from(shot.result.data, "base64"));
    }
    results.push({
      n,
      file,
      bytes: shot.result && shot.result.data ? shot.result.data.length : 0,
      probe: probe.result && probe.result.result ? probe.result.result.value : "",
    });
  }
  console.log(JSON.stringify({ base, results }));
  ws.close();
}

main().catch((e) => {
  console.error("CDP error: " + e.message);
  process.exit(1);
});
