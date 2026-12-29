//! The free AI's day ledger (`api/ai.mjs`, the proxy every make's requests go through), run under
//! Node as Vercel runs it: a reply the client leaves before its usage is booked at least what the
//! gateway bills for it, so one client never spends past its share of the day. And its windows:
//! a request it refuses takes nothing from the others on its instance.

#![forbid(unsafe_code)]

use std::io::Write;
use std::process::{Command, Stdio};

/// Runs the real handler for one client, back to back, a minute apart: each request answered by
/// the stream on stdin in parts of 61 bytes (lines and chars split), the client leaving where the
/// stream ends (before its usage), until a request is refused. Prints how many went through and
/// the refusal's status.
const DRIVER: &str = r#"
import { EventEmitter } from 'node:events';
import { pathToFileURL } from 'node:url';
const { default: handler } = await import(pathToFileURL(process.argv[1]).href);
process.env.AI_GATEWAY_API_KEY = 'test';
const parts = [];
for await (const p of process.stdin) parts.push(p);
const sse = Buffer.concat(parts);
const messages = [{ role: 'user', content: 'x'.repeat(9000) }];
const body = Buffer.from(JSON.stringify({ model: 'zai/glm-5.3', max_tokens: 6144, messages }));
let [t, n, status] = [Date.now(), 0, 200];
Date.now = () => t;
while (status === 200) {
  t += 61e3;
  const headers = { origin: 'https://h.test', host: 'h.test', 'x-forwarded-for': '10.0.0.1' };
  const req = { method: 'POST', headers, async *[Symbol.asyncIterator]() { yield body; } };
  const res = Object.assign(new EventEmitter(), { statusCode: 0, headersSent: false });
  res.writableFinished = false;
  res.setHeader = () => {};
  res.write = () => { res.headersSent = true; };
  res.end = () => { res.writableFinished = true; };
  globalThis.fetch = async (_, { signal }) => ({
    ok: true,
    status: 200,
    headers: { get: () => null },
    body: (async function* () {
      for (let i = 0; i < sse.length; i += 61) yield sse.subarray(i, i + 61);
      res.emit('close');
      if (signal.aborted) throw new Error('the client left');
    })() });
  await handler(req, res);
  status = res.statusCode;
  n += status === 200 ? 1 : 0;
}
console.log(n, status);
"#;

/// An SSE event with `text` in its delta's `key`.
fn delta(key: &str, text: &str) -> String {
    let text = text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n");
    format!("data: {{\"choices\":[{{\"delta\":{{\"{key}\":\"{text}\"}}}}]}}\n\n")
}

#[test]
fn a_client_that_leaves_before_the_usage_never_spends_past_its_share() {
    let proxy = include_str!("../../../api/ai.mjs");
    for line in ["const DAY_BUDGET = 40 / 30;", "const CLIENT_SHARE = 1 / 2;"] {
        assert!(proxy.contains(line), "{line}");
    }
    // As Baseten streams GLM 5.3: about 3 tokens an event (Fireworks sends one), 2.7 chars a
    // token. 700 events of thinking and 200 of a program: 8,500 chars, 3,150 tokens, billed
    // with 2,400 of its 2,500 tokens in cached: $0.0001400 + $0.000624 + $0.01386 = $0.014624.
    let mut sse = String::new();
    for _ in 0..700 {
        sse += &delta("reasoning", "thinking.");
    }
    for _ in 0..200 {
        sse += &delta("content", "label \"\u{2192}\";\n");
    }
    let billed = 14_624u64;
    let share = 40_000_000 / 30 / 2;
    let api = concat!(env!("CARGO_MANIFEST_DIR"), "/../../api/ai.mjs");
    let node = Command::new("node")
        .args(["--input-type=module", "-e", DRIVER, api])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn();
    let mut node = node.expect("node runs the free AI's proxy, as Vercel does: install Node");
    node.stdin.take().unwrap().write_all(sse.as_bytes()).unwrap();
    let out = node.wait_with_output().unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    let (n, status) = said.trim().split_once(' ').expect("the driver's count");
    let n: u64 = n.parse().unwrap();
    // Refused for the day's budget, never for the request windows, after spending at most the
    // client's share as billed, and not booked so far over that it gets less than half of it.
    assert_eq!(status, "402", "{said}");
    assert!(n * billed <= share && n * billed * 2 > share, "{n} requests: {said}");
}

/// One request, the gateway answering each try with the next status of argv[2] (comma-separated,
/// 200 streams a word, any other says which try it was), each answer a real `Response`, as the
/// platform's fetch gives: one whose body was read cannot be read again. Prints the client's
/// status, each try's gateway options and, of a refusal, what the client was told.
const TRIES: &str = r#"
import { EventEmitter } from 'node:events';
import { pathToFileURL } from 'node:url';
const { default: handler } = await import(pathToFileURL(process.argv[1]).href);
process.env.AI_GATEWAY_API_KEY = 'test';
const statuses = process.argv[2].split(',').map(Number);
const body = Buffer.from(JSON.stringify({ model: 'zai/glm-5.3', messages: [{ role: 'user', content: 'x' }] }));
const headers = { origin: 'https://h.test', host: 'h.test', 'x-forwarded-for': '10.0.0.2' };
const req = { method: 'POST', headers, async *[Symbol.asyncIterator]() { yield body; } };
const res = Object.assign(new EventEmitter(), { statusCode: 0, headersSent: false, writableFinished: false });
let sent = '';
res.setHeader = () => {};
res.write = (part) => { res.headersSent = true; sent += Buffer.from(part); };
res.end = (part = '') => { res.writableFinished = true; sent += part; };
const asked = [];
globalThis.fetch = async (_, { body }) => {
  asked.push(JSON.stringify(JSON.parse(body).providerOptions.gateway));
  const status = statuses.shift();
  const sse = 'data: {"choices":[{"delta":{"content":"hi"}}]}\n\n';
  const refusal = JSON.stringify({ error: { message: `try ${asked.length}: ${status}` } });
  return new Response(status === 200 ? sse : refusal, { status });
};
await handler(req, res);
const told = res.statusCode === 200 ? [] : [JSON.parse(sent).error.message];
console.log([res.statusCode, ...asked, ...told].join('\n'));
"#;

#[test]
fn a_busy_provider_is_asked_again_then_any_other_and_a_bad_request_never() {
    let api = concat!(env!("CARGO_MANIFEST_DIR"), "/../../api/ai.mjs");
    let run = |statuses: &str| {
        let args = ["--input-type=module", "-e", TRIES, api, statuses];
        let out = Command::new("node").args(args).output();
        let out = out.expect("node runs the free AI's proxy: install Node");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    let only = r#"{"only":["fireworks"],"models":["zai/glm-5.3-flash"]}"#;
    let any = r#"{"order":["fireworks"]}"#;
    assert_eq!(run("200"), ["200", only].join("\n"));
    assert_eq!(run("503,429,200"), ["200", only, only, any].join("\n"));
    // Busy to the last: the client gets the last try's own status and words (a 429 reads as
    // busy, try again in a minute), never "couldn't reach the AI".
    assert_eq!(run("429,503,503"), ["503", only, only, any, "try 3: 503"].join("\n"));
    assert_eq!(run("503,503,429"), ["429", only, only, any, "try 3: 429"].join("\n"));
    assert_eq!(run("400"), ["400", only, "try 1: 400"].join("\n"));
}

/// Five addresses each post 100 times what is no request (nothing, JSON cut short, no messages,
/// a message of no role, a body over the size), 2.1 s apart, under their own windows; then a
/// sixth asks well, and five more go on asking well, as far apart, until one is refused; then a
/// twelfth asks well, and posts nothing. The gateway answers each request it gets with a word
/// and a usage that cost nothing. Prints what the first 500 were told (each status and how many
/// got it), the sixth's status, how many of the five's went through and the status that stopped
/// them, the twelfth's two statuses, and how many requests the gateway got.
const FLOOD: &str = r#"
import { EventEmitter } from 'node:events';
import { pathToFileURL } from 'node:url';
const { default: handler } = await import(pathToFileURL(process.argv[1]).href);
process.env.AI_GATEWAY_API_KEY = 'test';
let [t, sent] = [Date.now(), 0];
Date.now = () => t;
const usage = { prompt_tokens: 1, completion_tokens: 1, cost: 0 };
const sse = `data: ${JSON.stringify({ choices: [{ delta: { content: 'hi' } }], usage })}\n\n`;
globalThis.fetch = async () => {
  sent += 1;
  return new Response(sse, { status: 200 });
};
const post = async (from, body) => {
  const headers = { origin: 'https://h.test', host: 'h.test', 'x-forwarded-for': from };
  const parts = async function* () { yield Buffer.from(body); };
  const req = { method: 'POST', headers, [Symbol.asyncIterator]: parts };
  const res = Object.assign(new EventEmitter(), { statusCode: 0, headersSent: false });
  res.writableFinished = false;
  res.setHeader = () => {};
  res.write = () => { res.headersSent = true; };
  res.end = () => { res.writableFinished = true; };
  await handler(req, res);
  return res.statusCode;
};
const message = { role: 'user', content: 'x' };
const good = JSON.stringify({ model: 'zai/glm-5.3-flash', max_tokens: 1, messages: [message] });
const robot = JSON.stringify({ messages: [{ role: 'robot', content: 'x' }] });
const bad = ['', good.slice(0, -2), '{}', robot, 'x'.repeat(97 << 10)];
const told = {};
for (let i = 0; i < 100; i++) {
  t += 2100;
  for (let a = 1; a <= 5; a++) {
    const status = await post(`10.1.0.${a}`, bad[(i + a) % bad.length]);
    told[status] = (told[status] || 0) + 1;
  }
}
const sixth = await post('10.2.0.1', good);
let [n, status] = [0, 200];
while (status === 200 && n < 1000) {
  if (n % 5 === 0) t += 2100;
  status = await post(`10.3.0.${1 + n % 5}`, good);
  n += status === 200 ? 1 : 0;
}
const twelfth = [await post('10.4.0.1', good), await post('10.4.0.1', '')];
const each = Object.entries(told).map(([s, k]) => `${s}x${k}`).sort().join(',');
console.log(each, sixth, n, status, ...twelfth, sent);
"#;

#[test]
fn a_request_refused_takes_nothing_from_the_instances_others() {
    let proxy = include_str!("../../../api/ai.mjs");
    // The numbers the driver's pace keeps under (a client's 30 a minute and 120 an hour), and
    // the instance's own, which four clients' requests can reach in an hour.
    let windows = "const PER_CLIENT = 120;\nconst PER_MINUTE = 30;\nconst PER_INSTANCE = 400;";
    assert!(proxy.contains(windows), "{windows}");
    let api = concat!(env!("CARGO_MANIFEST_DIR"), "/../../api/ai.mjs");
    let out = Command::new("node").args(["--input-type=module", "-e", FLOOD, api]).output();
    let out = out.expect("node runs the free AI's proxy: install Node");
    let said = String::from_utf8_lossy(&out.stdout);
    let said: Vec<&str> = said.split_whitespace().collect();
    let [bad, sixth, through, stopped, twelfth, nothing, sent] = said[..] else {
        panic!("the driver's line: {said:?} {}", String::from_utf8_lossy(&out.stderr));
    };
    // Each of the 500 was told what was wrong with it (400 of them a bad body, 100 one too long),
    // none that the instance had had enough: more of them than its window holds, and it counted
    // none, so whoever asked well next was answered.
    assert_eq!((bad, sixth), ("400x400,413x100", "200"), "{said:?}");
    // The window is still kept, of the requests that reach the gateway: the 400th is the last in
    // the hour, from clients each far under their own 120, and a client that has asked nothing
    // yet is then refused too (and still told when its body is no request).
    assert_eq!((through, stopped, twelfth, nothing), ("399", "429", "429", "400"), "{said:?}");
    assert_eq!(sent, "400", "{said:?}");
}
