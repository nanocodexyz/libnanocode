import { createServer } from "node:http";

const port = Number(process.argv[2] ?? 8787);
const code = 'text(JSON.stringify(await tools.spawn_enemy({ kind: "slime", count: 3 })));';
let calls = 0;

function sse(response, events) {
  response.writeHead(200, { "content-type": "text/event-stream" });
  response.end(events.map(([event, data]) => "event: " + event + "\ndata: " + JSON.stringify(data) + "\n\n").join(""));
}

createServer((request, response) => {
  let body = "";
  request.on("data", chunk => (body += chunk)).on("end", () => {
    const input = JSON.parse(body);
    calls++;
    const results = input.messages.flatMap(entry => (Array.isArray(entry.content) ? entry.content.filter(block => block.type === "tool_result") : []));
    const answered = results.length > 0;
    const [block, delta] = answered
      ? [{ type: "text", text: "" }, { type: "text_delta", text: "Three slimes are on the field." }]
      : [{ type: "tool_use", id: "toolu_" + calls, name: "exec", input: {} }, { type: "input_json_delta", partial_json: JSON.stringify({ code }) }];
    sse(response, [
      ["message_start", { type: "message_start", message: { id: "msg_" + calls, type: "message", role: "assistant", model: input.model, content: [], stop_reason: null, stop_sequence: null, usage: { input_tokens: 8, output_tokens: 0 } } }],
      ["content_block_start", { type: "content_block_start", index: 0, content_block: block }],
      ["content_block_delta", { type: "content_block_delta", index: 0, delta }],
      ["content_block_stop", { type: "content_block_stop", index: 0 }],
      ["message_delta", { type: "message_delta", delta: { stop_reason: answered ? "end_turn" : "tool_use", stop_sequence: null }, usage: { output_tokens: 4 } }],
      ["message_stop", { type: "message_stop" }],
    ]);
  });
}).listen(port, "127.0.0.1", () => console.log("mock model on http://127.0.0.1:" + port));
