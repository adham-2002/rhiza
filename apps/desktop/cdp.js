// Minimal CDP client for the SpiderGit webview: connects to the WebView2 debugging port,
// evaluates one JavaScript expression, and prints the JSON result. Node 22 ships a global WebSocket.
const port = process.env.SG_CDP_PORT || "9333";
const expr = process.argv[2];
const outPath = process.argv[3] || "";

async function main() {
  const list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  const page = list.find((t) => t.type === "page");
  if (!page) throw new Error("no page target: " + JSON.stringify(list));
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  let id = 0;
  const pending = new Map();
  const send = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const mid = ++id;
      pending.set(mid, { resolve, reject });
      ws.send(JSON.stringify({ id: mid, method, params }));
    });
  await new Promise((res, rej) => {
    ws.onopen = res;
    ws.onerror = rej;
  });
  ws.onmessage = (ev) => {
    const msg = JSON.parse(ev.data);
    if (msg.id && pending.has(msg.id)) {
      const { resolve } = pending.get(msg.id);
      pending.delete(msg.id);
      resolve(msg);
    }
  };

  if (outPath) {
    const shot = await send("Page.captureScreenshot", { format: "png" });
    if (shot.result && shot.result.data) {
      const fs = require("node:fs");
      fs.writeFileSync(outPath, Buffer.from(shot.result.data, "base64"));
      console.log(JSON.stringify({ screenshot: outPath, bytes: shot.result.data.length }));
    } else {
      console.log(JSON.stringify({ screenshotError: shot.error || shot }));
    }
    ws.close();
    return;
  }

  const res = await send("Runtime.evaluate", {
    expression: expr,
    returnByValue: true,
    awaitPromise: true,
  });
  console.log(JSON.stringify(res.result && res.result.result ? res.result.result.value : res));
  ws.close();
}

main().catch((e) => {
  console.error("CDP error: " + e.message);
  process.exit(1);
});
