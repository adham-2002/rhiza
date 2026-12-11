// CommonJS CDP driver: read a JS expression from a file, evaluate it in the SpiderGit webview,
// wait, then capture a JPEG frame. Prints JSON { value, data }.
const fs = require("node:fs");
const port = process.env.SG_CDP_PORT || "9333";
const exprFile = process.argv[2];
const waitMs = Number(process.argv[3] || 1200);

async function main() {
  const expr = fs.readFileSync(exprFile, "utf8");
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
  const r = await send("Runtime.evaluate", {
    expression: expr,
    returnByValue: true,
    awaitPromise: true,
  });
  const value = r.result && r.result.result ? r.result.result.value : null;
  await new Promise((res) => setTimeout(res, waitMs));
  const shot = await send("Page.captureScreenshot", { format: "jpeg", quality: 60 });
  console.log(
    JSON.stringify({ value, data: shot.result && shot.result.data ? shot.result.data : "" }),
  );
  ws.close();
}

main().catch((e) => {
  console.error("CDP error: " + e.message);
  process.exit(1);
});
