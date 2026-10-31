import fs from "node:fs";
import WebSocket from "ws";

const [, , action, ...args] = process.argv;
const targets = await fetch("http://127.0.0.1:9222/json/list").then((r) => r.json());
const target = targets.find((item) => item.type === "page" && item.title === "Aico") ?? targets[0];
if (!target) throw new Error("no CDP page target");

const ws = new WebSocket(target.webSocketDebuggerUrl);
let nextId = 1;
const pending = new Map();
const events = [];
ws.on("message", (raw) => {
  const message = JSON.parse(raw.toString());
  if (message.id && pending.has(message.id)) {
    const { resolve, reject } = pending.get(message.id);
    pending.delete(message.id);
    if (message.error) reject(new Error(JSON.stringify(message.error)));
    else resolve(message.result);
  } else if (message.method) {
    events.push(message);
    if (action === "logs") {
      if (message.method === "Runtime.consoleAPICalled") {
        const values = message.params.args.map((arg) => arg.value ?? arg.description ?? arg.type);
        console.log(`[console.${message.params.type}]`, ...values);
      }
      if (message.method === "Runtime.exceptionThrown") {
        console.log("[exception]", message.params.exceptionDetails.text, message.params.exceptionDetails.exception?.description ?? "");
      }
    }
  }
});
await new Promise((resolve, reject) => {
  ws.once("open", resolve);
  ws.once("error", reject);
});

function send(method, params = {}) {
  const id = nextId++;
  return new Promise((resolve, reject) => {
    pending.set(id, { resolve, reject });
    ws.send(JSON.stringify({ id, method, params }));
  });
}

async function evaluate(expression) {
  const result = await send("Runtime.evaluate", {
    expression,
    awaitPromise: true,
    returnByValue: true,
    userGesture: true,
  });
  if (result.exceptionDetails) {
    throw new Error(result.exceptionDetails.exception?.description ?? result.exceptionDetails.text);
  }
  return result.result?.value;
}

await send("Page.enable");
await send("Runtime.enable");
const viewportWidth = Number(process.env.CDP_WIDTH || 1440);
const viewportHeight = Number(process.env.CDP_HEIGHT || 900);
if (process.env.CDP_NO_EMULATE !== "1") {
  await send("Emulation.setDeviceMetricsOverride", {
    width: viewportWidth,
    height: viewportHeight,
    deviceScaleFactor: 1,
    mobile: false,
  });
}

try {
  if (action === "eval") {
    console.log(JSON.stringify(await evaluate(args.join(" ")), null, 2));
  } else if (action === "screenshot") {
    const path = args[0] ?? "ui-screenshot.png";
    const result = await send("Page.captureScreenshot", { format: "png", captureBeyondViewport: false });
    fs.writeFileSync(path, Buffer.from(result.data, "base64"));
    console.log(path);
  } else if (action === "click") {
    const selector = args[0];
    console.log(
      await evaluate(`(() => { const el = document.querySelector(${JSON.stringify(selector)}); if (!el) return "not found"; el.click(); return "clicked"; })()`),
    );
  } else if (action === "type") {
    const [selector, text] = args;
    console.log(
      await evaluate(`(() => {
        const el = document.querySelector(${JSON.stringify(selector)});
        if (!el) return "not found";
        const proto = el.tagName === "TEXTAREA" ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
        const setter = Object.getOwnPropertyDescriptor(proto, "value").set;
        setter.call(el, ${JSON.stringify(text)});
        el.dispatchEvent(new Event("input", { bubbles: true }));
        el.focus();
        return "typed";
      })()`),
    );
  } else if (action === "mouseclick") {
    const selector = args[0];
    const point = await evaluate(`(() => { const el=document.querySelector(${JSON.stringify(selector)}); if(!el) return null; const r=el.getBoundingClientRect(); return {x:r.x+r.width/2,y:r.y+r.height/2}; })()`);
    if (!point) {
      console.log("not found");
    } else {
      await send("Input.dispatchMouseEvent", { type: "mouseMoved", x: point.x, y: point.y });
      await send("Input.dispatchMouseEvent", { type: "mousePressed", x: point.x, y: point.y, button: "left", clickCount: 1 });
      await send("Input.dispatchMouseEvent", { type: "mouseReleased", x: point.x, y: point.y, button: "left", clickCount: 1 });
      console.log("clicked at", point);
    }
  } else if (action === "move") {
    const x = Number(args[0] ?? 4);
    const y = Number(args[1] ?? 4);
    await send("Input.dispatchMouseEvent", { type: "mouseMoved", x, y });
    console.log("moved", x, y);
  } else if (action === "key") {
    const key = args[0] ?? "Enter";
    await send("Input.dispatchKeyEvent", { type: "keyDown", key, code: key, windowsVirtualKeyCode: key === "Enter" ? 13 : 0 });
    await send("Input.dispatchKeyEvent", { type: "keyUp", key, code: key, windowsVirtualKeyCode: key === "Enter" ? 13 : 0 });
    console.log("key sent");
  } else if (action === "clicktext") {
    const text = args[0] ?? "";
    const point = await evaluate(`(() => {
      const els = [...document.querySelectorAll('*')].filter((el) =>
        el.offsetParent !== null && (el.textContent || '').trim().includes(${JSON.stringify(text)})
      );
      if (!els.length) return null;
      els.sort((a, b) => a.getBoundingClientRect().width * a.getBoundingClientRect().height - b.getBoundingClientRect().width * b.getBoundingClientRect().height);
      const el = els[0];
      const r = el.getBoundingClientRect();
      return { x: r.x + r.width / 2, y: r.y + r.height / 2, tag: el.tagName, text: (el.textContent || '').trim().slice(0, 50) };
    })()`);
    if (!point) {
      console.log("not found");
    } else {
      await send("Input.dispatchMouseEvent", { type: "mouseMoved", x: point.x, y: point.y });
      await send("Input.dispatchMouseEvent", { type: "mousePressed", x: point.x, y: point.y, button: "left", clickCount: 1 });
      await send("Input.dispatchMouseEvent", { type: "mouseReleased", x: point.x, y: point.y, button: "left", clickCount: 1 });
      console.log("clicked", point.tag, JSON.stringify(point.text));
    }
  } else if (action === "scrollshot") {
    const path = args[0] ?? "ui-scroll.png";
    const selector = args[1] ?? ".markdown";
    await evaluate(`(() => { const els=[...document.querySelectorAll('.overflow-y-auto')]; const el=els.find(e=>e.querySelector(${JSON.stringify(selector)})); if(el) el.scrollTop=0; return true; })()`);
    const result = await send("Page.captureScreenshot", { format: "png", captureBeyondViewport: false });
    fs.writeFileSync(path, Buffer.from(result.data, "base64"));
    console.log(path);
  } else if (action === "logs") {
    await new Promise((resolve) => setTimeout(resolve, Number(args[0] ?? 3000)));
  } else {
    console.log("unknown action");
  }
} finally {
  ws.close();
}
