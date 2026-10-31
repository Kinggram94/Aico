import http from "node:http";

const PORT = Number(process.env.MOCK_LLM_PORT || 8899);

const server = http.createServer((req, res) => {
  if (req.method === "GET" && req.url?.startsWith("/v1/models")) {
    res.writeHead(200, { "content-type": "application/json" });
    res.end(
      JSON.stringify({
        object: "list",
        data: [
          { id: "mock-reasoner", object: "model" },
          { id: "mock-chat", object: "model" },
        ],
      }),
    );
    return;
  }

  if (req.method === "POST" && req.url?.startsWith("/v1/chat/completions")) {
    let raw = "";
    req.on("data", (chunk) => (raw += chunk));
    req.on("end", () => {
      let body = {};
      try {
        body = JSON.parse(raw);
      } catch {}
      const messages = Array.isArray(body.messages) ? body.messages : [];
      const last = messages[messages.length - 1] || {};
      const content =
        typeof last.content === "string"
          ? last.content
          : Array.isArray(last.content)
            ? last.content.map((part) => part.text || "").join(" ")
            : "";
      console.log(
        `[mock] model=${body.model} messages=${messages.length} stream=${body.stream} last=${JSON.stringify(content).slice(0, 80)}`,
      );

      res.writeHead(200, {
        "content-type": "text/event-stream; charset=utf-8",
        "cache-control": "no-cache",
        connection: "keep-alive",
      });

      const fence = String.fromCharCode(96).repeat(3);
      const answer = [
        "你好，我是 **Aico**。",
        "",
        "一个安静、轻量的桌面 AI 对话客户端：直接连接你的 API，数据只留在本机。",
        "",
        "### 当前能力",
        "",
        "- 流式输出与思考过程",
        "- Markdown、公式与代码高亮",
        "- 多会话、分支、搜索与导出",
        "",
        fence + "ts",
        "const aico = { local: true, streaming: true };",
        fence,
        "",
        "| 主题 | 状态 |",
        "| --- | --- |",
        "| 深色 | 默认 |",
        "| 浅色 | 支持 |",
        "",
        "行内公式 $E = mc^2$，也可以渲染整段公式。",
      ].join(String.fromCharCode(10));
      const reasoning =
        "用户想了解 Aico。先给一句定位，再列出关键能力，并用代码块、表格和公式演示渲染。";

      let index = 0;
      let reasoningIndex = 0;
      const send = (payload) => res.write(`data: ${JSON.stringify(payload)}\n\n`);

      const timer = setInterval(() => {
        if (reasoningIndex < reasoning.length) {
          const piece = reasoning.slice(reasoningIndex, reasoningIndex + 8);
          reasoningIndex += 8;
          send({
            id: "mock",
            object: "chat.completion.chunk",
            choices: [{ index: 0, delta: { reasoning_content: piece } }],
          });
          return;
        }
        if (index < answer.length) {
          const piece = answer.slice(index, index + 6);
          index += 6;
          send({
            id: "mock",
            object: "chat.completion.chunk",
            choices: [{ index: 0, delta: { content: piece } }],
          });
          return;
        }
        clearInterval(timer);
        send({
          id: "mock",
          object: "chat.completion.chunk",
          choices: [{ index: 0, delta: {}, finish_reason: "stop" }],
          usage: { prompt_tokens: 128, completion_tokens: 96, total_tokens: 224 },
        });
        res.write("data: [DONE]\n\n");
        res.end();
      }, 24);

      res.on("close", () => clearInterval(timer));
    });
    return;
  }

  res.writeHead(404, { "content-type": "application/json" });
  res.end(JSON.stringify({ error: { message: "not found" } }));
});

server.listen(PORT, "127.0.0.1", () => {
  console.log(`[mock] listening on http://127.0.0.1:${PORT}`);
});
