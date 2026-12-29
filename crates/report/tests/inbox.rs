//! The inbox (`api/feedback.mjs`, where every report goes), run under Node as Vercel runs it,
//! GitHub stood in for: what is no report, or too large to read whole, is refused and never
//! filed as an empty issue, and the largest report the desktop builds is taken.

#![forbid(unsafe_code)]

use std::io::Write;
use std::process::{Command, Stdio};

/// Posts each line of stdin to the real handler as a request's body, in parts of 16 KiB; GitHub
/// answers that no issue is open and makes one on a POST. Prints a line a request: its status,
/// then, if an issue was filed for it, the issue's title and the chars of the body it was given
/// (the footer apart). A line that begins `@address ` comes from that address, any other from
/// 10.0.0.3.
const DRIVER: &str = r#"
import { pathToFileURL } from 'node:url';
process.env.GH_TELEMETRY_TOKEN = 'test';
const { default: handler } = await import(pathToFileURL(process.argv[1]).href);
const parts = [];
for await (const p of process.stdin) parts.push(p);
const [say, filed] = [console.log, []];
console.log = () => {};
globalThis.fetch = async (url, init = {}) => {
  if (init.method !== 'POST') return new Response(url.includes('/search/') ? '{"items":[]}' : '[]');
  const issue = JSON.parse(init.body);
  filed.push(`${issue.title} | ${issue.body.split('\n\n---\n')[0].length}`);
  return new Response(JSON.stringify({ html_url: 'u', number: filed.length }), { status: 201 });
};
for (const line of Buffer.concat(parts).toString('utf8').split('\n')) {
  const named = line.match(/^@(\S+) (.*)$/s);
  const [from, body] = named ? [named[1], named[2]] : ['10.0.0.3', line];
  const headers = { origin: 'https://h.test', host: 'h.test', 'x-forwarded-for': from };
  const req = { method: 'POST', headers, async *[Symbol.asyncIterator]() {
    for (let i = 0; i < body.length; i += 16384) yield Buffer.from(body.slice(i, i + 16384));
  } };
  const res = { statusCode: 0, setHeader() {}, end() {} };
  const before = filed.length;
  await handler(req, res);
  say([res.statusCode, ...filed.slice(before)].join(' '));
}
"#;

/// What the inbox answers each of `bodies` (none holds a line break), a line each.
fn inbox(bodies: &[&str]) -> Vec<String> {
    let api = concat!(env!("CARGO_MANIFEST_DIR"), "/../../api/feedback.mjs");
    let node = Command::new("node")
        .args(["--input-type=module", "-e", DRIVER, api])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn();
    let mut node = node.expect("node runs the inbox, as Vercel does: install Node");
    node.stdin.take().unwrap().write_all(bodies.join("\n").as_bytes()).unwrap();
    let out = node.wait_with_output().unwrap();
    String::from_utf8_lossy(&out.stdout).lines().map(String::from).collect()
}

#[test]
fn what_is_no_report_or_too_large_to_read_is_refused_and_nothing_is_filed() {
    let inbox_js = include_str!("../../../api/feedback.mjs");
    assert!(inbox_js.contains("const MAX_BODY = 32 << 10;"));
    let report = report::report("error", "It broke", "b", "c3");
    // Over the limit, the body is never read whole: it was filed as "[feedback] feedback", an
    // empty issue, and answered 201, so the desktop took it for delivered. So was the word
    // `null`, a list, a number, a string; an object that says nothing is no report either.
    let large = report::report("feedback", "t", &"x".repeat(40_000), "a1");
    let most = report::report("feedback", "t", &"x".repeat((32 << 10) - 60), "a2");
    assert!(most.len() <= 32 << 10 && large.len() > 32 << 10);
    let said = inbox(&[&report, &large, "null", "[]", "7", "\"text\"", "{", "{}", &most]);
    let refused = ["413", "400", "400", "400", "400", "400", "400"];
    assert_eq!(said[0], "201 [error] It broke (c3) | 1");
    assert_eq!(said[1..8], refused);
    assert_eq!(said[8], format!("201 [feedback] t (a2) | {}", (32 << 10) - 60));
    // A refusal the desktop drops its report at (413, 400: it would never go), so what it
    // builds must fit: the text is cut by what it takes as JSON (a control char is six bytes
    // there, a quote two), under as many notes as a report shows, each as long as a note gets.
    (0..report::NOTES).for_each(|_| report::note(&"\"".repeat(2 * report::NOTE_MAX)));
    let device = platform::Device { agent: "\"".repeat(400), touch: true };
    let windows = "terminal, ".repeat(48);
    let ctx =
        report::Context { device, screen: (390.0, 844.0, 3.0), theme: "Mono".into(), windows };
    let text = ["It froze.\n", &"\u{1}".repeat(40_000)].concat();
    let body = report::body(&text, Some(&ctx));
    let json = report::report("feedback", &report::title(&text), &body, "0123456789abcdef");
    assert!(json.len() <= 32 << 10, "{} bytes", json.len());
    let said = inbox(&[&json]);
    let filed = said[0].strip_prefix("201 [feedback] It froze. (0123456789abcdef) | ");
    let chars: usize = filed.and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("{said:?}"));
    assert!(chars == body.trim().chars().count() && chars > 8000, "{chars}");
}

/// What is refused takes nothing from the others: fifteen addresses that each post twenty
/// times what is no report (all an address may in an hour) leave the inbox open to a sixteenth,
/// where they had filled the instance's hour and silenced it. An IPv6 home is one address,
/// whichever of its addresses posts.
#[test]
fn what_is_refused_costs_the_others_nothing_and_an_ipv6_home_is_one_address() {
    let nothing: Vec<String> =
        (0..15).flat_map(|a| (0..20).map(move |_| format!("@10.1.0.{a} {{"))).collect();
    let good = report::report("feedback", "It works", "b", "d4");
    let from = |address: &str, body: &str| format!("@{address} {body}");
    let mut posts: Vec<String> = nothing;
    posts.push(from("10.2.0.1", &good));
    // One past its twenty, an address is refused whatever it sends; another is not.
    posts.push(from("10.1.0.0", &good));
    // A home's /64, written three ways, has twenty between its addresses.
    let home =
        ["2001:db8:0:1::1", "2001:0db8:0000:0001:aaaa::2", "2001:DB8:0:1:ffff:ffff:ffff:ffff"];
    posts.extend((0..21).map(|i| from(home[i % 3], "{")));
    posts.push(from("2001:db8:0:2::1", "{"));
    let lines: Vec<&str> = posts.iter().map(String::as_str).collect();
    let said = inbox(&lines);
    assert!(said[..300].iter().all(|s| s == "400"), "{:?}", &said[..3]);
    assert_eq!(said[300], "201 [feedback] It works (d4) | 1");
    assert_eq!(said[301], "429");
    assert!(said[302..322].iter().all(|s| s == "400") && said[322] == "429", "{:?}", &said[302..]);
    assert_eq!(said[323], "400", "the next /64 is another home");
}
