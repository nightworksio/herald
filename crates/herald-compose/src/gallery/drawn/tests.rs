use serde_json::{Value, json};

use super::{
    Look, SHOWN_LINES, SHOWN_MESSAGES, WRAP, drawn, drawn_lines, escaped, looks, unescaped,
    unlinked, unmarked, unquoted, wrapped,
};

fn sent(bodies: &[Value]) -> Value {
    json!({
        "title": "a title",
        "parts": ["a part"],
        "steps": [{ "step": "post", "requests": bodies.iter().map(|body| json!({ "body": body })).collect::<Vec<_>>() }],
    })
}

fn look(title: Option<&str>, lines: &[&str], buttons: &[&str], accent: Option<&str>) -> Look {
    Look {
        title: title.map(str::to_owned),
        lines: lines.iter().map(|line| (*line).to_owned()).collect(),
        buttons: buttons.iter().map(|button| (*button).to_owned()).collect(),
        accent: accent.map(str::to_owned),
    }
}

#[test]
fn a_block_kit_message_shows_its_header_sections_and_buttons() {
    let body = json!({ "blocks": [
        { "type": "header", "text": { "text": "a header" } },
        { "type": "section", "text": { "text": "see <https://example.org|this> or <https://example.org>" } },
        { "type": "actions", "elements": [{ "text": { "text": "Open" } }, { "text": { "text": "Close" } }] },
    ] });
    assert_eq!(
        looks("slack", &sent(&[body])),
        [look(
            Some("a header"),
            &["see this or https://example.org"],
            &["Open", "Close"],
            None
        )]
    );
}

#[test]
fn a_discord_message_shows_its_content_embeds_fields_colour_and_buttons() {
    let body = json!({
        "content": "a content",
        "embeds": [
            { "title": "a title", "color": 255, "description": "a description", "fields": [{ "name": "a", "value": "b" }] },
            { "title": "a second", "color": 1 },
        ],
        "components": [{ "components": [{ "label": "Open" }] }],
    });
    assert_eq!(
        looks("discord", &sent(&[body])),
        [look(
            Some("a title"),
            &["a content", "a description", "a: b"],
            &["Open"],
            Some("#0000ff")
        )]
    );
}

#[test]
fn a_teams_card_shows_its_first_bold_block_as_its_title_every_other_block_and_its_actions() {
    let body = json!({ "attachments": [{ "content": {
        "body": [
            { "type": "TextBlock", "text": "a\\-title", "weight": "Bolder" },
            { "type": "TextBlock", "text": "bold too", "weight": "Bolder" },
            { "type": "Container", "items": [{ "type": "TextBlock", "text": "in a container" }] },
            { "type": "ColumnSet", "columns": [{ "type": "Column", "items": [{ "type": "TextBlock", "text": "in a column" }] }] },
            { "type": "Image" },
        ],
        "actions": [{ "title": "Open" }],
    } }] });
    assert_eq!(
        looks("teams", &sent(&[body])),
        [look(
            Some("a-title"),
            &["bold too", "in a container", "in a column"],
            &["Open"],
            None
        )]
    );
}

#[test]
fn matrix_and_mastodon_show_their_plain_text() {
    assert_eq!(
        looks("matrix", &sent(&[json!({ "body": "one\ntwo" })])),
        [look(None, &["one", "two"], &[], None)]
    );
    assert_eq!(
        looks("mastodon", &sent(&[json!({ "status": "a status" })])),
        [look(None, &["a status"], &[], None)]
    );
}

#[test]
fn an_email_shows_its_subject_and_plain_text_part() {
    use base64::Engine as _;
    let message = "From: a\r\nSubject: a subject\r\n\r\n--b\r\nContent-Type: text/plain; charset=utf-8\r\n\r\ncaf=C3=A9 is =\r\nhere =ZZ\r\n--b\r\nContent-Type: text/html\r\n\r\n<p>no</p>\r\n--b--\r\n";
    let body = json!({ "Content": { "Raw": { "Data": base64::engine::general_purpose::STANDARD.encode(message) } } });
    assert_eq!(
        looks("email", &sent(&[body])),
        [look(Some("a subject"), &["café is here =ZZ"], &[], None)]
    );
    let unsplit = base64::engine::general_purpose::STANDARD.encode("Subject: a subject");
    let unread = sent(&[
        json!({ "Content": { "Raw": { "Data": unsplit } } }),
        json!({ "Content": { "Raw": { "Data": "not base64!" } } }),
    ]);
    assert_eq!(
        looks("email", &unread),
        [look(Some("a title"), &["a part"], &[], None)]
    );
    let textless = base64::engine::general_purpose::STANDARD.encode("To: a\r\n\r\nno part");
    assert_eq!(
        looks(
            "email",
            &sent(&[json!({ "Content": { "Raw": { "Data": textless } } })])
        ),
        [look(Some("a title"), &["a part"], &[], None)]
    );
}

#[test]
fn a_message_of_a_format_not_read_or_holding_nothing_shows_the_announcement_or_why_it_is_unsent() {
    assert_eq!(
        looks("elsewhere", &sent(&[json!({ "text": "x" })])),
        [look(Some("a title"), &["a part"], &[], None)]
    );
    assert_eq!(
        looks(
            "slack",
            &sent(&[json!({ "blocks": [] }), json!({ "text": "no blocks" })])
        ),
        [look(Some("a title"), &["a part"], &[], None)]
    );
    assert_eq!(
        looks(
            "slack",
            &json!({ "title": null, "parts": null, "steps": [], "unsent": "a reason" })
        ),
        [look(None, &["a reason"], &[], None)]
    );
    assert_eq!(
        looks(
            "teams",
            &sent(&[
                json!({ "attachments": [{ "content": { "body": [{ "type": "TextBlock", "text": "a", "weight": "Bolder" }] } }] })
            ])
        ),
        [look(Some("a"), &[], &[], None)]
    );
}

#[test]
fn a_served_document_shows_its_content_as_text() {
    let served = json!({ "served": { "document": { "content": "<p>a &amp; b &lt;c&gt; &quot;d&quot; &#39;e&#39;</p><ul><li>one</li></ul>tail<br>end<span" } } });
    assert_eq!(
        looks("activitypub", &served),
        [look(
            None,
            &["a & b <c> \"d\" 'e'", "one", "tail", "end"],
            &[],
            None
        )]
    );
}

#[test]
fn text_helpers_undo_each_format_s_markup() {
    assert_eq!(unlinked("a <b"), "a <b");
    assert_eq!(unlinked("<x|y><z>"), "yz");
    assert_eq!(unescaped("a\\\\b\\"), "a\\b");
    assert_eq!(unquoted("=4"), "=4");
    assert_eq!(unquoted("a=\r\nb\r\nc"), "ab\nc");
    assert_eq!(unmarked("a</h2>b"), "a\nb");
    assert_eq!(unmarked("&amp;lt;"), "&lt;");
    assert_eq!(escaped("<a & \"b\">"), "&lt;a &amp; &quot;b&quot;&gt;");
}

#[test]
fn a_line_wraps_at_a_space_or_mid_word_where_a_word_is_too_long() {
    assert_eq!(wrapped(""), [""]);
    let word = "x".repeat(WRAP);
    assert_eq!(
        wrapped(&format!("{word} y")),
        [word.clone(), "y".to_owned()]
    );
    assert_eq!(
        wrapped(&format!("{word}yz")),
        [word.clone(), "yz".to_owned()]
    );
    let over = "x".repeat(WRAP - 1);
    assert_eq!(
        wrapped(&format!("{over} y")),
        [over.clone(), "y".to_owned()]
    );
    assert_eq!(wrapped(&"z".repeat(WRAP * 2 + 1)).len(), 3);
    let filled = format!("{} y", "x".repeat(WRAP - 2));
    assert_eq!(wrapped(&filled), std::slice::from_ref(&filled));
    let short = "a ".repeat(WRAP / 2);
    assert_eq!(wrapped(short.trim_end()), [short.trim_end()]);
    assert_eq!(wrapped(&format!("{} b", short.trim_end())).len(), 2);
}

#[test]
fn a_message_shows_so_many_lines_and_a_drawing_so_many_messages_saying_how_many_more() {
    let lines = |count: usize| look(None, &vec!["a"; count], &[], None);
    assert_eq!(drawn_lines(&lines(SHOWN_LINES)).len(), SHOWN_LINES);
    let cut = drawn_lines(&lines(SHOWN_LINES + 2));
    assert_eq!(cut.len(), SHOWN_LINES + 1);
    assert_eq!(cut[SHOWN_LINES], "… 2 more lines");
    let many = sent(&vec![json!({ "body": "a" }); SHOWN_MESSAGES + 1]);
    let drawing = drawn("matrix", &many);
    assert_eq!(
        drawing.matches("stroke=\"#d0d7de\"").count(),
        SHOWN_MESSAGES
    );
    assert!(drawing.contains(">… 1 more messages</text>"));
    let enough = drawn(
        "matrix",
        &sent(&vec![json!({ "body": "a" }); SHOWN_MESSAGES]),
    );
    assert!(!enough.contains("more messages"));
}

#[test]
fn a_drawing_holds_no_script_no_remote_resource_and_escapes_what_it_shows() {
    let body = json!({ "blocks": [
        { "type": "header", "text": { "text": "<script>" } },
        { "type": "actions", "elements": [{ "text": { "text": "a & b" } }] },
    ] });
    let drawing = drawn("slack", &sent(&[body]));
    assert!(drawing.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
    assert!(drawing.contains("class=\"destination\">slack</text>"));
    assert!(drawing.contains("class=\"title\">&lt;script&gt;</text>"));
    assert!(drawing.contains("text-anchor=\"middle\">a &amp; b</text>"));
    assert!(!drawing.contains("<script"));
    assert!(!drawing.contains("href"));
}
