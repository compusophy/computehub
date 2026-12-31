//! A wiki's dump (MediaWiki's XML, `pages-articles`) as text to read, for the law: what a
//! library is worth on text newer than a model, and on prose without its markup. An
//! [`Article`] is a page of news: of the main namespace, no redirect, carrying a
//! `{{date|...}}`; [`pages`] are an encyclopedia's. Pages are numbered as they are made, so
//! "before" is a lower number, whatever was edited since. [`prose`] is a page as a person
//! reads it: no markup, no list of sources, no links to what was written after it.

/// An article of a dump.
pub struct Article {
    /// Its page's number.
    pub id: u64,
    /// Its headline.
    pub title: String,
    /// What its `{{date|...}}` says.
    pub date: String,
    /// That date's year, 0 when it names none.
    pub year: u32,
    /// Its headline, a blank line, and its [`prose`].
    pub text: String,
    /// The headlines it names as related news: earlier articles on the same story.
    pub related: Vec<String>,
}

/// A title as a wiki tells titles apart: spaces for underscores, its first letter a capital.
pub fn name(title: &str) -> String {
    let title = title.replace('_', " ");
    let mut letters = title.trim().chars();
    letters.next().map_or(String::new(), |c| c.to_ascii_uppercase().to_string() + letters.as_str())
}

/// What lies in `s` between the first `open` and the `close` after it.
fn between<'a>(s: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let a = s.find(open)? + open.len();
    let b = a + s[a..].find(close)?;
    Some(&s[a..b])
}

/// XML's text, as it was written.
fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&")
}

/// Where `needle` (ASCII) begins in `s`, whatever the case of its letters.
fn find(s: &str, needle: &str) -> Option<usize> {
    s.as_bytes().windows(needle.len()).position(|w| w.eq_ignore_ascii_case(needle.as_bytes()))
}

/// The last number of four digits in `date`.
fn year(date: &str) -> u32 {
    let words = date.split(|c: char| !c.is_ascii_digit()).filter(|w| w.len() == 4);
    words.filter_map(|w| w.parse().ok()).next_back().unwrap_or(0)
}

/// The namespaces a dump older than the `<ns>` tag names in its titles.
const SPACES: [&str; 12] = [
    "talk",
    "user",
    "user talk",
    "wikipedia",
    "wikipedia talk",
    "image",
    "image talk",
    "mediawiki",
    "template",
    "help",
    "category",
    "portal",
];

/// The pages of `xml` that are articles (the main namespace, no redirects), in its order: each
/// one's number, title and wikitext.
fn each(xml: &str, mut f: impl FnMut(u64, String, String)) {
    let mut rest = xml;
    while let Some(a) = rest.find("<page>") {
        let Some(len) = rest[a..].find("</page>") else { break };
        if let Some((id, title, wiki)) = page(&rest[a..a + len]) {
            f(id, title, wiki);
        }
        rest = &rest[a + len..];
    }
}

fn page(page: &str) -> Option<(u64, String, String)> {
    let title = unescape(between(page, "<title>", "</title>")?);
    let main = match between(page, "<ns>", "</ns>") {
        Some(ns) => ns == "0",
        None => !title
            .split_once(':')
            .is_some_and(|(space, _)| SPACES.contains(&space.to_ascii_lowercase().as_str())),
    };
    if !main || page.contains("<redirect ") {
        return None;
    }
    let id = between(page, "<id>", "</id>")?.parse().ok()?;
    let tag = &page[page.find("<text ")?..];
    let open = tag.find('>')?;
    if tag[..open].ends_with('/') {
        return None;
    }
    let wiki = unescape(between(&tag[open..], ">", "</text>")?);
    let redirect = wiki.trim_start().get(..9).is_some_and(|w| w.eq_ignore_ascii_case("#redirect"));
    (!redirect).then_some((id, title, wiki))
}

/// The articles of `xml`, a dump of news, in its order: its pages that carry a date.
pub fn articles(xml: &str) -> Vec<Article> {
    let mut out = Vec::new();
    each(xml, |id, title, wiki| {
        let Some(at) = find(&wiki, "{{date|").map(|at| at + "{{date|".len()) else { return };
        let Some(end) = wiki[at..].find("}}") else { return };
        let date = wiki[at..at + end].trim().to_string();
        let text = format!("{title}\n\n{}", prose(&wiki));
        out.push(Article { id, title, year: year(&date), date, text, related: related(&wiki) });
    });
    out
}

/// The pages of `xml`, a dump of an encyclopedia, in its order: each one's number, and its
/// title, a blank line and its [`prose`].
pub fn pages(xml: &str) -> Vec<(u64, String)> {
    let mut out = Vec::new();
    each(xml, |id, title, wiki| out.push((id, format!("{title}\n\n{}", prose(&wiki)))));
    out
}

/// A heading's words, in small letters.
fn heading(line: &str) -> String {
    line.trim().trim_matches('=').trim().to_ascii_lowercase()
}

/// The headlines `wiki` names under "Related news": `{{wikinews|headline|date}}`, or a link.
fn related(wiki: &str) -> Vec<String> {
    let (mut out, mut inside) = (Vec::new(), false);
    for line in wiki.lines() {
        if line.starts_with("==") {
            inside = heading(line) == "related news";
            continue;
        }
        let mut rest = if inside { line } else { "" };
        while let Some(a) = find(rest, "{{wikinews|") {
            let after = &rest[a + "{{wikinews|".len()..];
            let end = after.find("}}").unwrap_or(after.len());
            let said = parts(&after[..end]);
            let title = said.iter().find_map(|p| p.trim().strip_prefix("title="));
            out.extend(title.or(said.first().copied()).map(|t| t.trim().to_string()));
            rest = &after[end..];
        }
        let mut rest = if inside { line } else { "" };
        while let Some(link) = between(rest, "[[", "]]") {
            out.extend(link.split('|').next().map(|t| t.trim().to_string()));
            rest = &rest[rest.find("]]").map_or(rest.len(), |e| e + 2)..];
        }
    }
    out
}

/// The headings an article's prose ends at: its sources, and what points to later pages.
const ENDS: [&str; 10] = [
    "sources",
    "source",
    "related news",
    "related stories",
    "related articles",
    "external links",
    "external link",
    "sister links",
    "references",
    "see also",
];

/// `wiki` up to the first heading of [`ENDS`].
fn ended(wiki: &str) -> &str {
    let mut at = 0;
    for line in wiki.split_inclusive('\n') {
        if line.starts_with("==") && ENDS.contains(&heading(line).as_str()) {
            return &wiki[..at];
        }
        at += line.len();
    }
    wiki
}

/// `text` without what lies from each `open` to the `close` after it (to its end, unclosed).
fn cut(text: &str, open: &str, close: &str) -> String {
    let (mut out, mut rest) = (String::with_capacity(text.len()), text);
    while let Some(a) = rest.find(open) {
        out.push_str(&rest[..a]);
        rest = rest[a..].find(close).map_or("", |b| &rest[a + b + close.len()..]);
    }
    out + rest
}

/// `text` without its elements `name`, what they hold included.
fn element(text: &str, name: &str) -> String {
    let (open, close) = (format!("<{name}"), format!("</{name}>"));
    let (mut out, mut rest) = (String::with_capacity(text.len()), text);
    while let Some(a) = rest.find(&open) {
        out.push_str(&rest[..a]);
        let after = &rest[a + open.len()..];
        let (named, tag) = (after.starts_with(['>', ' ', '/', '\n']), after.find('>'));
        rest = match tag {
            Some(tag) if named && after[..tag].ends_with('/') => &after[tag + 1..],
            Some(tag) if named => {
                after[tag..].find(&close).map_or("", |b| &after[tag + b + close.len()..])
            }
            _ => {
                out.push_str(&open);
                after
            }
        };
    }
    out + rest
}

/// `text` without its tags (what they hold stays), a `<br>` a line's end.
fn tags(text: &str) -> String {
    let (mut out, mut rest) = (String::with_capacity(text.len()), text);
    while let Some(a) = rest.find('<') {
        out.push_str(&rest[..a]);
        let after = &rest[a + 1..];
        let named = after.starts_with(|c: char| c.is_ascii_alphabetic() || c == '/');
        match after.find(['>', '\n']) {
            Some(end) if named && after[end..].starts_with('>') => {
                if after[..end].to_ascii_lowercase().starts_with("br") {
                    out.push('\n');
                }
                rest = &after[end + 1..];
            }
            _ => {
                out.push('<');
                rest = after;
            }
        }
    }
    out + rest
}

/// `text` with each `open` ... `close`, the innermost first, replaced by what `with` makes of
/// what it holds. One never closed is left out, with all after it.
fn nested(text: &str, open: &str, close: &str, with: &dyn Fn(&str) -> String) -> String {
    let (mut out, mut begun, mut rest) = (String::with_capacity(text.len()), Vec::new(), text);
    while let Some(c) = rest.chars().next() {
        if rest.starts_with(open) {
            begun.push(out.len());
            rest = &rest[open.len()..];
        } else if let Some(from) = begun.last().copied().filter(|_| rest.starts_with(close)) {
            begun.pop();
            let made = with(&out[from..]);
            out.truncate(from);
            out.push_str(&made);
            rest = &rest[close.len()..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out.truncate(begun.first().copied().unwrap_or(out.len()));
    out
}

/// What a template holds, cut at each `|` that is in no link.
fn parts(inner: &str) -> Vec<&str> {
    let (mut out, mut from, mut deep, mut i) = (Vec::new(), 0, 0usize, 0);
    let bytes = inner.as_bytes();
    while i < bytes.len() {
        if bytes[i..].starts_with(b"[[") || bytes[i..].starts_with(b"]]") {
            deep = if bytes[i] == b'[' { deep + 1 } else { deep.saturating_sub(1) };
            i += 2;
            continue;
        }
        if bytes[i] == b'|' && deep == 0 {
            out.push(&inner[from..i]);
            from = i + 1;
        }
        i += 1;
    }
    out.push(&inner[from..]);
    out
}

/// What a reader sees of a template: a link to an encyclopedia's page (`w`) its words, a date
/// its date; of any other, nothing.
fn template(inner: &str) -> String {
    let parts = parts(inner);
    let name = parts.first().map_or(String::new(), |n| n.trim().to_ascii_lowercase());
    let said: Vec<&str> = parts.iter().skip(1).map(|p| p.trim()).collect();
    let plain = || said.iter().filter(|p| !p.contains('=')).copied();
    match name.as_str() {
        "w" => plain().take(2).last().unwrap_or_default().to_string(),
        "date" | "nowrap" => said.first().copied().unwrap_or_default().to_string(),
        _ => String::new(),
    }
}

/// What a reader sees of a link: its words; of a file, a category or another language's page,
/// nothing.
fn link(inner: &str) -> String {
    let (target, piped) = (inner.split('|').next().unwrap_or_default().trim(), inner.contains('|'));
    let label = inner.rsplit('|').next().unwrap_or_default().trim();
    let Some((space, page)) = target.split_once(':') else {
        return label.to_string();
    };
    let tongue = (2..=3).contains(&space.len()) && space.bytes().all(|b| b.is_ascii_lowercase());
    match space.to_ascii_lowercase().as_str() {
        "file" | "image" | "media" | "category" => String::new(),
        _ if tongue && !piped => String::new(),
        _ if piped => label.to_string(),
        "" | "w" => page.trim_start_matches(':').to_string(),
        _ => target.to_string(),
    }
}

/// `text` with each link out of the wiki (`[http://... words]`) as its words.
fn outside(text: &str) -> String {
    let (mut out, mut rest) = (String::with_capacity(text.len()), text);
    while let Some(a) = rest.find('[') {
        out.push_str(&rest[..a]);
        let after = &rest[a + 1..];
        let web = ["http://", "https://", "//"].iter().any(|w| after.starts_with(w));
        match after.find([']', '\n']) {
            Some(end) if web && after[end..].starts_with(']') => {
                let words = after[..end].split_once(char::is_whitespace);
                out.push_str(words.map_or("", |w| w.1.trim()));
                rest = &after[end + 1..];
            }
            _ => {
                out.push('[');
                rest = after;
            }
        }
    }
    out + rest
}

/// `text` line by line: a heading its words, a list's item its words, runs of spaces one, blank
/// lines one.
fn lines(text: &str) -> String {
    let (mut out, mut gap) = (String::with_capacity(text.len()), false);
    for line in text.lines() {
        let line = line.trim();
        let line = match line.starts_with("==") {
            true => line.trim_matches('=').trim(),
            false => line.trim_start_matches(['*', '#', ':', ';']).trim(),
        };
        if line.is_empty() || (line.starts_with("__") && line.ends_with("__")) {
            gap = !out.is_empty();
            continue;
        }
        if std::mem::take(&mut gap) {
            out.push('\n');
        }
        let mut spaced = false;
        for c in line.chars() {
            let space = c.is_whitespace();
            if !(space && spaced) {
                out.push(if space { ' ' } else { c });
            }
            spaced = space;
        }
        out.push('\n');
    }
    out
}

/// An article's wikitext as a person reads it: its dateline and its paragraphs, up to its
/// sources.
pub fn prose(wiki: &str) -> String {
    let text = cut(ended(wiki), "<!--", "-->");
    let text = tags(&element(&element(&text, "ref"), "gallery"));
    let text = nested(&text, "{|", "|}", &|_| String::new());
    let text = nested(&text, "{{", "}}", &template);
    let text = outside(&nested(&text, "[[", "]]", &link));
    let text = text.replace("'''", "").replace("''", "");
    let text = text.replace("&nbsp;", " ").replace("&ndash;", "–").replace("&mdash;", "—");
    lines(&text.replace("&amp;", "&").replace("&quot;", "\""))
}
