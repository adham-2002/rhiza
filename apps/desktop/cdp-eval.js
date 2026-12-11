// Run one JavaScript expression in the SpiderGit webview and capture a frame afterwards.
const port = process.env.SG_CDP_PORT || "9333";
const expr = process.argv[2] || "1";
const waitMs = Number(process.argv[3] || 1200);

async function main() {
  const list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  const page = list.find((t) => t.type === "page");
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
