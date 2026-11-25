// SPDX-License-Identifier: Apache-2.0
// A stdio MCP server that claude starts. It passes the tool list and the calls on to the bridge.
import { request } from "node:http";
import { createInterface } from "node:readline";

const VERSIONS = ["2025-06-18", "2025-03-26", "2024-11-05"];
const { CLAVISXRD_RELAY_URL: url, CLAVISXRD_RELAY_TOKEN: token } = process.env;

/** node:http, as fetch gives up on a reply that takes five minutes and a fit may take longer. */
function relay(path, body) {
  return new Promise((ok, no) => {
    const req = request(`${url}${path}`, { method: "POST", headers: { authorization: `Bearer ${token}`, "content-type": "application/json" } }, async (res) => {
      try {
        let text = "";
        for await (const c of res.setEncoding("utf8")) text += c;
        const value = JSON.parse(text);
        if (res.statusCode === 200) ok(value);
        else no(new Error(value.error));
      } catch (e) {
        no(e);
      }
    });
    req.on("error", no);
    req.end(JSON.stringify(body));
  });
}

async function answer(method, params) {
  switch (method) {
    case "initialize":
      return {
        protocolVersion: VERSIONS.includes(params?.protocolVersion) ? params.protocolVersion : VERSIONS[0],
        capabilities: { tools: {} },
        serverInfo: { name: "clavisxrd", version: "0.1.0" },
      };
    case "ping":
      return {};
    case "tools/list":
      return relay("/relay/tools", {});
    case "tools/call": {
      const r = await relay("/relay/call", { name: params?.name, arguments: params?.arguments ?? {} });
      return { content: [{ type: "text", text: r.text }], isError: r.isError };
    }
    default:
      throw Object.assign(new Error(`method not found: ${method}`), { code: -32601 });
  }
}

createInterface({ input: process.stdin }).on("line", async (line) => {
  const send = (m) => process.stdout.write(JSON.stringify({ jsonrpc: "2.0", ...m }) + "\n");
  let m;
  try {
    m = JSON.parse(line);
  } catch {
    return send({ id: null, error: { code: -32700, message: "parse error" } });
  }
  if (m?.id === undefined || typeof m.method !== "string") return;
  try {
    send({ id: m.id, result: await answer(m.method, m.params) });
  } catch (e) {
    send({ id: m.id, error: { code: e.code === -32601 ? e.code : -32603, message: e.message } });
  }
});
