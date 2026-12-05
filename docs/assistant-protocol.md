# Hissabeth Assistant Protocol, version 1

The Hissabeth PWA (bench.hissabeth.org, this repository, GPLv3) offers an
optical design assistant backed by a hosted service. This document is the
whole contract between the two. The PWA is one client of it; the service
behind it is not part of this repository.

## Roles

| Party        | Holds                                                                                                                                     |
| ------------ | ----------------------------------------------------------------------------------------------------------------------------------------- |
| Client (PWA) | Conversations, in the browser only (IndexedDB). The optical workspace and every tool, executed locally in WebAssembly. The user's tokens. |
| Gateway      | System instructions, model choice, tool policy, metering. No conversation state.                                                          |
| Console      | Accounts, sign-in, credit purchases and grants, usage history.                                                                            |

The gateway is **stateless**. Every request carries the whole conversation
the model should see. The assistant's agent loop runs in the client: the
gateway answers one model round per request, the client executes the tool
calls that round asked for, and sends the results back in the next request.

## Data retention

The gateway does not persist request or response content: messages, tool
calls, tool results and images exist only for the duration of a request.
It records, per request, the account, time, model, token counts, credits
charged and outcome, which billing and abuse prevention need. Logging,
caching and replay in any proxy between the gateway and model providers are
off, and providers are used under zero-retention terms.

## Discovery

The client is built with one URL, the gateway origin
(`VITE_HISSABETH_GATEWAY_URL`, e.g. `https://gateway.hissabeth.org`). Every
other address comes from:

```
GET {gateway}/.well-known/hissabeth-assistant
```

```json
{
    "protocols": [1],
    "api": "https://gateway.hissabeth.org/v1",
    "authorize": "https://console.hissabeth.org/oauth/authorize",
    "token": "https://gateway.hissabeth.org/oauth/token",
    "revoke": "https://gateway.hissabeth.org/oauth/revoke",
    "console": "https://console.hissabeth.org",
    "client_id": "hissabeth-bench"
}
```

- `protocols` lists the protocol versions the gateway speaks. A client that
  finds none it knows shows the assistant as unavailable.
- `console` is where users manage their account and buy credits.
- Optional `pricing` and `privacy` give pages the client may link to.
- Addresses may move to another domain; clients must not assume any of them
  shares a site with the client or with each other. The client caches this
  document for the session only.

## Authentication

OAuth 2.1 authorization code flow with PKCE (S256), public client, no client
secret, no cookies.

1. The client creates a random `code_verifier` and `state`, keeps both in
   `sessionStorage`, and navigates to
   `{authorize}?response_type=code&client_id={client_id}&redirect_uri={redirect}&code_challenge={S256(verifier)}&code_challenge_method=S256&state={state}`.
   `redirect` is the client origin followed by `/`, e.g.
   `https://bench.hissabeth.org/`. The console accepts only registered
   redirect URIs.
2. The console signs the user in and redirects to
   `{redirect}?code=…&state=…` (or `?error=…&state=…`).
3. The client checks `state`, removes the parameters from the address bar,
   and exchanges the code:

    ```
    POST {token}
    Content-Type: application/x-www-form-urlencoded

    grant_type=authorization_code&code=…&redirect_uri=…&client_id=…&code_verifier=…
    ```

4. The response:

    ```json
    { "access_token": "…", "token_type": "Bearer", "expires_in": 3600, "refresh_token": "…" }
    ```

    The client stores the tokens in IndexedDB and sends
    `Authorization: Bearer {access_token}` to `{api}`.

Refreshing uses `grant_type=refresh_token&refresh_token=…&client_id=…`.
Refresh tokens rotate: each refresh returns a new one and invalidates the
old. A client that receives `401` from `{api}` refreshes once and retries;
if refreshing fails it discards its tokens and asks the user to sign in.

Signing out: `POST {revoke}` with `token={refresh_token}&client_id=…`, then
the client discards its tokens whatever the response.

Token errors follow RFC 6749 (`{"error":"invalid_grant"}` with status 400).

## Requests to the API

Every request to `{api}` carries:

- `Authorization: Bearer {access_token}`
- `Hissabeth-Client: {client_id}/{version}`, e.g. `hissabeth-bench/0.1.1`

CORS: the gateway allows the registered client origins, the `Authorization`,
`Content-Type` and `Hissabeth-Client` request headers, and does not use
credentials mode.

### Errors

Any non-2xx response has the body

```json
{ "error": { "code": "insufficient_credits", "message": "Human-readable text" } }
```

| Status | `code`                 | Client behaviour                                                                   |
| ------ | ---------------------- | ---------------------------------------------------------------------------------- |
| 400    | `bad_request`          | Show the message.                                                                  |
| 401    | `unauthorized`         | Refresh once and retry; otherwise ask to sign in.                                  |
| 402    | `insufficient_credits` | Offer the console to buy credits.                                                  |
| 413    | `context_too_long`     | Compact the conversation (below) and retry once.                                   |
| 426    | `client_outdated`      | Ask the user to reload the app. `error.minimum` names the oldest accepted version. |
| 429    | `rate_limited`         | Show the message. `Retry-After` gives seconds.                                     |
| 502    | `upstream_error`       | Show the message.                                                                  |
| 503    | `unavailable`          | Show the message.                                                                  |

### Credits

Usage is metered and charged in credits. Amounts are JSON numbers of
credits, at most three decimals. Credits come as purchases, which do not
expire, and as grants (promotions), which may; grants are spent first,
earliest expiry first.

### `GET {api}/me`

```json
{
    "account": { "id": "acct_…", "name": "Ada", "email": "ada@example.org" },
    "credits": {
        "balance": 812.5,
        "grants": [{ "amount": 100, "expires_at": "2027-01-31T00:00:00Z" }]
    }
}
```

`balance` includes the grants listed.

### Messages

A conversation is an array of messages:

```ts
type Part =
    | { type: 'text'; text: string }
    | {
          type: 'image';
          mime: 'image/png' | 'image/jpeg' | 'image/webp' | 'image/gif';
          data: string;
      }; // base64

type Message =
    | { role: 'user'; content: Part[] }
    | { role: 'assistant'; content: Part[]; tool_calls?: ToolCall[] } // text parts only
    | { role: 'tool'; tool_call_id: string; content: string; is_error?: boolean }
    | { role: 'summary'; content: string }; // from compaction, first message only

type ToolCall = { id: string; name: string; arguments: Record<string, unknown> };
```

There is no system message: the gateway supplies its own instructions. A
`summary`, when present, stands for the conversation before it.

### Tools

```ts
type Tool = { name: string; description: string; input_schema: Record<string, unknown> };
```

The client sends the tools it can execute, as its WebAssembly backend
describes them. The gateway offers the model only the tools on its own
allow list for that client version and may replace their descriptions;
calls to tools the request did not declare are never returned.

### `POST {api}/turns`

One model round.

```json
{
    "messages": [{ "role": "user", "content": [{ "type": "text", "text": "Design a doublet" }] }],
    "tools": [
        { "name": "workspace_status", "description": "…", "input_schema": { "type": "object" } }
    ],
    "locale": "zh-CN"
}
```

`locale` is the interface language; the assistant still answers in the
language the user writes.

The gateway checks the account's balance before starting and answers with
an error status if it cannot. Otherwise it responds `200` with
`Content-Type: text/event-stream`:

```
event: text_delta
data: {"text":"Let me look at "}

event: tool_call
data: {"id":"call_1","name":"workspace_status","arguments":{}}

event: usage
data: {"credits":0.42,"balance":812.08}

event: done
data: {"stop":"tool_calls"}
```

| Event        | Data                   | Meaning                                                                                    |
| ------------ | ---------------------- | ------------------------------------------------------------------------------------------ |
| `text_delta` | `{ text }`             | Append to the assistant's text for this round.                                             |
| `tool_call`  | `ToolCall`             | A complete call. Arguments are already parsed.                                             |
| `usage`      | `{ credits, balance }` | Credits charged for this round and the balance after. Sent once, before `done` or `error`. |
| `done`       | `{ stop }`             | `end_turn`, `tool_calls` or `max_tokens`. Last event.                                      |
| `error`      | `{ code, message }`    | The round failed after the stream began. Last event. Codes as above.                       |

After `done` with `stop: "tool_calls"` the client appends the assistant
message (its text and calls) and one `tool` message per call, in call order,
then sends the next round. Results longer than 24 000 characters are
truncated by the client. The gateway refuses (`bad_request`) more than 32
rounds since the last user message; the client stops at 16.

### `POST {api}/compact`

Replaces a long conversation with a summary.

```json
{ "messages": [/* … */], "locale": "zh-CN" }
```

```json
{ "summary": "…", "usage": { "credits": 0.8, "balance": 811.28 } }
```

The client keeps the summary as a `summary` message, followed by the
messages it chooses to keep verbatim (the PWA keeps the latest user message
and what followed it), and stores the result in place of the old history.

## Versioning

New fields may appear in any response and new events in any stream; clients
ignore what they do not know. Changes that old clients cannot ignore get a
new protocol version, which the gateway adds to `protocols` while it still
serves the old one. The gateway refuses clients it no longer serves with
`426 client_outdated`.
