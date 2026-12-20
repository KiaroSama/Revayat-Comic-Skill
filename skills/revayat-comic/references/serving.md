# Run the pipeline over MCP or loopback HTTP

Use the CLI directly when the host can run a subprocess. Both server transports run the same stages with the same arguments. Paths refer to files on the machine running `revayat-comic`.

## MCP over stdio

```bash
revayat-comic serve --stdio
```

Register the server in a client that supports MCP stdio:

```json
{
  "mcpServers": {
    "revayat-comic": {
      "command": "revayat-comic",
      "args": ["serve", "--stdio"]
    }
  }
}
```

### Requests and replies

Start with a separate `initialize` request. Include the requested protocol,
a capabilities object and the client name and version.

```json
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"reader","version":"1.0"}}}
```

If the client supports the returned version (`2025-03-26`), send
`notifications/initialized`. This [protocol revision](https://modelcontextprotocol.io/specification/2025-03-26/basic#batching)
accepts one request or a batch per UTF-8 line. For example, send this as one line.

```json
[{"jsonrpc":"2.0","id":"ready","method":"ping"},{"jsonrpc":"2.0","id":2,"method":"tools/list"}]
```

Expect one array of replies. Match them by ID. Use distinct strings or integers.
Notifications omit the ID and get no reply, even when the whole batch consists
of notifications. An empty batch is one invalid request (`-32600`).
Malformed initialization fields, a non-string `tools/list` cursor or an
invalid argument list produce a protocol error (`-32602`). If the tool
ran and reported a failure, read `result.isError` and its text report.

### Calling a tool

Call `tools/list` to see available tools. Each tool takes the stage's CLI arguments as an `args` array of strings or numbers. For example, the `revayat_worksheet` tool accepts:

```json
{"args":["build","--doc","/path/to/work/comic.json","--worksheets","/path/to/work/worksheets"]}
```

Run `revayat-comic doctor --json` directly on the server machine and check `ok` before starting. The doctor command is not a pipeline tool.

## Loopback HTTP

Set `REVAYAT_HTTP_TOKEN` in the server environment before starting. Keep it out of command history and logs. Send it in the `X-Revayat-Token` header on every request.

```bash
revayat-comic serve --http 127.0.0.1:8765
```

`GET /tools` lists the tools. `POST /tools/{stage}` runs one stage, using the same JSON body as the MCP call. Use `127.0.0.1:0` to choose a free port; the server writes the bound address to stderr. It accepts loopback addresses only.

At most two expensive page operations run at once per HTTP server. HTTP 503 with `kind: busy` and `retryable: true` means the operation did not start. Wait for a slot before retrying. A disconnected client’s running job retains its slot until it finishes. Discovery and stdio are independent. Omit `args` or supply an array. Both transports reject explicit null.

Treat the listener as local file access. Only trusted clients should receive the token. In particular, avoid running the server for untrusted callers or forwarding the port to other machines.

## Read the result before proceeding

A completed stage returns `ok`, `exit`, and `report`. Check the report's findings as you would at the CLI. A request or dispatch failure returns `ok: false` and an `error`. MCP marks failed tool results with `isError`.

Keep one writer per workspace and wait for the current stage to finish before starting its dependent stage. Rendering crops over either transport still leaves the visual reading to the agent. Open the overview and sheets before writing a worksheet.
