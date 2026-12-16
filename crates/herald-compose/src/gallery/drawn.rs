//! A drawing of a message as its destination shows it, read from the
//! requests the destination is sent (ADR-0095 decision 5): an SVG holding
//! no script, no remote resource and no font but the reader's.

use std::fmt::Write as _;

use base64::Engine as _;
use lunarlight_xml::HtmlEscape;
use serde_json::Value;

/// The drawing's width, in pixels.
const WIDTH: usize = 720;

/// The height of one line of text, in pixels.
const LINE: usize = 20;

/// The space around and between the drawing's pieces, in pixels.
const GAP: usize = 16;

/// The characters a drawn line holds before it wraps.
const WRAP: usize = 84;

/// The lines of one message drawn before the rest are cut.
const SHOWN_LINES: usize = 18;

/// The messages drawn before the rest are cut.
const SHOWN_MESSAGES: usize = 4;

/// The colour of a message's edge where its destination gives none.
const ACCENT: &str = "#57606a";

/// How the drawing writes an element's text: `&`, `<` and `>` escaped.
const TEXT: HtmlEscape = HtmlEscape::new().quotes(false);
/// How the drawing writes an attribute's value: both quotes escaped too.
const VALUE: HtmlEscape = HtmlEscape::new();

/// One message as the drawing shows it.
#[derive(Debug, Default, PartialEq, Eq)]
struct Look {
    /// Its title, drawn bold.
    title: Option<String>,
    /// Its body, line by line.
    lines: Vec<String>,
    /// The label of each of its buttons.
    buttons: Vec<String>,
    /// The colour of its edge, where its destination gives one.
    accent: Option<String>,
}

/// A drawing of the message `json`, as `herald preview --format json`
/// gives it, as `destination` shows it.
#[must_use]
pub fn drawn(destination: &str, json: &Value) -> String {
    svg(destination, &looks(destination, json))
}

/// Each message `json` sends or serves, as `destination` shows it; the
/// announcement's own text where the destination's format is not read.
fn looks(destination: &str, json: &Value) -> Vec<Look> {
    if let Some(document) = json.pointer("/served/document") {
        return vec![Look {
            lines: text_lines(&unmarked(text(&document["content"]))),
            ..Look::default()
        }];
    }
    let bodies: Vec<&Value> = json["steps"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|step| step["requests"].as_array().into_iter().flatten())
        .map(|request| &request["body"])
        .collect();
    let read: Vec<Look> = bodies
        .into_iter()
        .filter_map(|body| looked(destination, body))
        .collect();
    if read.is_empty() {
        return vec![announced(json)];
    }
    read
}

/// The announcement `json` renders, as a message.
fn announced(json: &Value) -> Look {
    let lines = json["parts"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|part| text_lines(text(part)))
        .collect();
    Look {
        title: json["title"].as_str().map(str::to_owned),
        lines: match json["unsent"].as_str() {
            Some(why) => vec![why.to_owned()],
            None => lines,
        },
        ..Look::default()
    }
}

/// The message `body` sends, as `destination` shows it, where it is one.
fn looked(destination: &str, body: &Value) -> Option<Look> {
    let look = match destination {
        herald_dest_slack::KIND => slack(body),
        herald_dest_discord::KIND => Some(discord(body)),
        herald_dest_teams::KIND => teams(body),
        herald_dest_matrix::KIND => plain(&body["body"]),
        herald_dest_fediverse::MASTODON => plain(&body["status"]),
        herald_dest_email::KIND => email(body),
        _ => None,
    }?;
    (look.title.is_some() || !look.lines.is_empty()).then_some(look)
}

/// The text at `pointer` in `value`, or none.
fn at<'a>(value: &'a Value, pointer: &str) -> &'a str {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

/// `value`'s text, or none.
fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

/// The lines of `text`.
fn text_lines(text: &str) -> Vec<String> {
    text.lines().map(str::to_owned).collect()
}

/// A message of `text`'s lines alone.
fn plain(text: &Value) -> Option<Look> {
    Some(Look {
        lines: text_lines(text.as_str()?),
        ..Look::default()
    })
}

/// A Block Kit message: its header as the title, each section's text, and
/// each action's button.
fn slack(body: &Value) -> Option<Look> {
    let mut look = Look::default();
    for block in body["blocks"].as_array()? {
        match text(&block["type"]) {
            "header" => look.title = Some(at(block, "/text/text").to_owned()),
            "actions" => look.buttons.extend(
                block["elements"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|element| at(element, "/text/text").to_owned()),
            ),
            _ => look
                .lines
                .extend(text_lines(&unlinked(at(block, "/text/text")))),
        }
    }
    Some(look)
}

/// `text` with each of Slack's `<url|label>` links as its label and each
/// `<url>` as the URL.
fn unlinked(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let Some(end) = rest[start..].find('>') else {
            rest = &rest[start..];
            break;
        };
        let link = &rest[start + 1..start + end];
        out.push_str(link.split_once('|').map_or(link, |(_, label)| label));
        rest = &rest[start + end + 1..];
    }
    out.push_str(rest);
    out
}

/// A Discord message: its content, each embed's title, description and
/// fields, the first embed's colour, and each component's button.
fn discord(body: &Value) -> Look {
    let mut look = Look {
        lines: text_lines(text(&body["content"])),
        ..Look::default()
    };
    for embed in body["embeds"].as_array().into_iter().flatten() {
        if look.title.is_none() {
            look.title = embed["title"].as_str().map(str::to_owned);
        }
        if look.accent.is_none() {
            look.accent = embed["color"].as_u64().map(hex);
        }
        look.lines.extend(text_lines(text(&embed["description"])));
        for field in embed["fields"].as_array().into_iter().flatten() {
            look.lines.push(format!(
                "{}: {}",
                text(&field["name"]),
                text(&field["value"])
            ));
        }
    }
    look.buttons = body["components"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|row| row["components"].as_array().into_iter().flatten())
        .map(|button| text(&button["label"]).to_owned())
        .collect();
    look
}

/// `colour` as a CSS hex colour.
fn hex(colour: u64) -> String {
    format!("#{colour:06x}")
}

/// A Teams message: each Adaptive Card's first bold text block as the
/// title, every other text block, and each action's button.
fn teams(body: &Value) -> Option<Look> {
    let mut look = Look::default();
    for attachment in body["attachments"].as_array()? {
        let card = &attachment["content"];
        blocks(&card["body"], &mut look);
        look.buttons.extend(
            card["actions"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|action| text(&action["title"]).to_owned()),
        );
    }
    Some(look)
}

/// Each text block `elements` holds, at any depth, added to `look`.
fn blocks(elements: &Value, look: &mut Look) {
    for element in elements.as_array().into_iter().flatten() {
        if element["type"] == "TextBlock" {
            let shown = unescaped(text(&element["text"]));
            if element["weight"] == "Bolder" && look.title.is_none() {
                look.title = Some(shown);
            } else {
                look.lines.extend(text_lines(&shown));
            }
        }
        for nested in ["items", "columns"] {
            blocks(&element[nested], look);
        }
    }
}

/// `text` with each Markdown escape's backslash dropped.
fn unescaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(char) = chars.next() {
        if char == '\\' {
            out.extend(chars.next());
        } else {
            out.push(char);
        }
    }
    out
}

/// An email: its subject as the title and its plain text part.
fn email(body: &Value) -> Option<Look> {
    let raw = base64::engine::general_purpose::STANDARD
        .decode(body.pointer("/Content/Raw/Data")?.as_str()?)
        .ok()?;
    let message = String::from_utf8_lossy(&raw);
    let (head, rest) = message.split_once("\r\n\r\n")?;
    let title = head
        .lines()
        .find_map(|line| line.strip_prefix("Subject: "))
        .map(str::to_owned);
    let plain = rest
        .split_once("Content-Type: text/plain")
        .and_then(|(_, part)| part.split_once("\r\n\r\n"))
        .map_or("", |(_, part)| part);
    let plain = plain.split("\r\n--").next().unwrap_or_default();
    Some(Look {
        title,
        lines: text_lines(&unquoted(plain)),
        ..Look::default()
    })
}

/// `text` decoded from quoted-printable.
fn unquoted(text: &str) -> String {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        rest = after;
        if byte != b'=' {
            bytes.push(byte);
            continue;
        }
        if let Some(after) = rest.strip_prefix(b"\r\n") {
            rest = after;
            continue;
        }
        let decoded = rest
            .get(..2)
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match decoded {
            Some(decoded) => {
                bytes.push(decoded);
                rest = rest.get(2..).unwrap_or_default();
            }
            None => bytes.push(byte),
        }
    }
    String::from_utf8_lossy(&bytes).replace("\r\n", "\n")
}

/// `html`'s text: each tag dropped, a block's end as a line break, and
/// each entity HTML escapes text with as its character.
fn unmarked(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let end = rest[start..]
            .find('>')
            .map_or(rest.len(), |end| start + end + 1);
        let tag = &rest[start..end];
        if ["</p>", "</h", "</li>", "<br"]
            .iter()
            .any(|block| tag.starts_with(block))
        {
            out.push('\n');
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&amp;", "&"),
    ]
    .iter()
    .fold(out, |text, (entity, char)| text.replace(entity, char))
}

/// `line` wrapped at [`WRAP`] characters, at a space where one is.
fn wrapped(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for word in line.split(' ') {
        let fits = current.chars().count() + 1 + word.chars().count() <= WRAP;
        if !current.is_empty() && !fits {
            out.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
        let characters: Vec<char> = current.chars().collect();
        let mut pieces: Vec<String> = characters.chunks(WRAP).map(String::from_iter).collect();
        current = pieces.pop().unwrap_or_default();
        out.extend(pieces);
    }
    out.push(current);
    out
}

/// `look`'s lines as drawn: each wrapped, at most [`SHOWN_LINES`], the
/// rest said cut.
fn drawn_lines(look: &Look) -> Vec<String> {
    let all: Vec<String> = look.lines.iter().flat_map(|line| wrapped(line)).collect();
    if all.len() <= SHOWN_LINES {
        return all;
    }
    let more = all.len() - SHOWN_LINES;
    let mut shown: Vec<String> = all.into_iter().take(SHOWN_LINES).collect();
    shown.push(format!("… {more} more lines"));
    shown
}

/// The SVG drawing `looks` on `destination`, one under another.
fn svg(destination: &str, looks: &[Look]) -> String {
    let mut body = String::new();
    let mut y = GAP + LINE;
    let _ = writeln!(
        body,
        r#"  <text x="{GAP}" y="{y}" class="destination">{}</text>"#,
        TEXT.escape(destination)
    );
    y += GAP / 2;
    for look in looks.iter().take(SHOWN_MESSAGES) {
        y = message(look, y, &mut body);
    }
    if looks.len() > SHOWN_MESSAGES {
        y += LINE;
        let _ = writeln!(
            body,
            r#"  <text x="{GAP}" y="{y}" class="cut">… {} more messages</text>"#,
            looks.len() - SHOWN_MESSAGES
        );
    }
    let height = y + GAP;
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{height}" viewBox="0 0 {WIDTH} {height}" role="img">
  <style>
    text {{ font-family: system-ui, sans-serif; font-size: 14px; fill: #1f2328; }}
    .destination {{ font-size: 12px; fill: #57606a; }}
    .title {{ font-weight: bold; font-size: 15px; }}
    .button {{ font-size: 13px; }}
    .cut {{ fill: #57606a; font-style: italic; }}
  </style>
  <rect width="{WIDTH}" height="{height}" fill="#f6f8fa"/>
{body}</svg>
"##
    )
}

/// `look` drawn into `body` from `top`, returning where the next piece
/// starts.
fn message(look: &Look, top: usize, body: &mut String) -> usize {
    let lines = drawn_lines(look);
    let titled = usize::from(look.title.is_some());
    let buttoned = usize::from(!look.buttons.is_empty());
    let height = GAP * 2 + LINE * (titled + lines.len()) + (LINE + GAP) * buttoned;
    let accent = look.accent.as_deref().unwrap_or(ACCENT);
    let width = WIDTH - GAP * 2;
    let _ = writeln!(
        body,
        r##"  <rect x="{GAP}" y="{top}" width="{width}" height="{height}" rx="6" fill="#ffffff" stroke="#d0d7de"/>
  <rect x="{GAP}" y="{top}" width="4" height="{height}" fill="{}"/>"##,
        VALUE.escape(accent)
    );
    let left = GAP * 2;
    let mut y = top + GAP;
    if let Some(title) = &look.title {
        y += LINE;
        let _ = writeln!(
            body,
            r#"  <text x="{left}" y="{y}" class="title">{}</text>"#,
            TEXT.escape(title)
        );
    }
    for line in &lines {
        y += LINE;
        if line.is_empty() {
            continue;
        }
        let _ = writeln!(
            body,
            r#"  <text x="{left}" y="{y}" xml:space="preserve">{}</text>"#,
            TEXT.escape(line)
        );
    }
    if buttoned == 1 {
        y += GAP;
        let mut x = left;
        for label in &look.buttons {
            let wide = label.chars().count() * 8 + GAP * 2;
            let _ = writeln!(
                body,
                r##"  <rect x="{x}" y="{y}" width="{wide}" height="{LINE}" rx="4" fill="#ffffff" stroke="#8c959f"/>
  <text x="{}" y="{}" class="button" text-anchor="middle">{}</text>"##,
                x + wide / 2,
                y + LINE - 5,
                TEXT.escape(label)
            );
            x += wide + GAP / 2;
        }
    }
    top + height + GAP
}

#[cfg(test)]
mod tests;
