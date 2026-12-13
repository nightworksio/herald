//! RSS 2.0, RSS 1.0 and Atom 1.0 feeds, read from what their servers send.

#[cfg(test)]
mod feeds {
    use std::fmt::Write as _;

    use herald_core::itself::unversioned;
    use herald_core::{Cursor, Event, Kind, digest};
    use herald_ports::Response;
    use herald_sources_feed::{Feed, FeedOptions};
    use herald_wire::SourceError;
    use proptest::prelude::*;

    const ATOM: &str = include_str!("../fixtures/rust-blog.atom.xml");
    const RSS: &str = include_str!("../fixtures/this-week-in-rust.rss.xml");
    const RDF: &str = include_str!("../fixtures/debian-news.rdf.xml");
    const DATE: &str = "Sun, 01 Nov 2026 04:01:25 GMT";

    /// What the identity of each entry of the feed at `url` opens with.
    fn base(url: &str) -> String {
        let host = herald_core::Address::parse(url).unwrap().host().to_owned();
        format!("{host}/feed/{}", digest(url))
    }

    fn feed(url: &str) -> Feed {
        Feed::new(&FeedOptions {
            url: url.into(),
            ..FeedOptions::default()
        })
    }

    #[test]
    fn a_feed_is_given_by_its_web_address() {
        let options = |url: &str| FeedOptions {
            url: url.into(),
            ..FeedOptions::default()
        };
        assert_eq!(
            options("https://blog.rust-lang.org/feed.xml").check(),
            Ok(())
        );
        assert_eq!(
            options("file:///etc/passwd").check(),
            Err(
                "\"file:///etc/passwd\" is not a web address; give the feed's https:// URL"
                    .to_owned()
            )
        );
    }

    fn answer(status: u16, body: &str, date: bool) -> Response {
        let mut headers = vec![
            ("ETag".to_owned(), "\"6ae08b67-18539\"".to_owned()),
            (
                "Last-Modified".to_owned(),
                "Tue, 27 Oct 2026 11:30:47 GMT".to_owned(),
            ),
        ];
        if date {
            headers.push(("Date".to_owned(), DATE.to_owned()));
        }
        Response {
            status,
            headers,
            body: body.as_bytes().to_vec(),
        }
    }

    fn rss(items: &str) -> String {
        format!(
            "<?xml version=\"1.0\"?><rss version=\"2.0\" xmlns:content=\"http://purl.org/rss/1.0/modules/content/\"><channel><title>Notes</title>{items}</channel></rss>"
        )
    }

    fn atom(entries: &str) -> String {
        format!(
            "<feed xmlns=\"http://www.w3.org/2005/Atom\"><title type=\"html\">A &amp;amp; B</title>{entries}</feed>"
        )
    }

    #[test]
    fn an_atom_feed_s_entries_become_events_newest_first_with_the_validators() {
        let blog = feed("https://blog.rust-lang.org/feed.xml");
        let polled = blog.entries(&answer(200, ATOM, true)).unwrap();
        assert_eq!(polled.events.len(), 10);
        let newest = &polled.events[0];
        assert_eq!(
            newest.identity().as_str(),
            format!(
                "{}#https://blog.rust-lang.org/2026/10/26/how-to-fund-rust-contributors/",
                base("https://blog.rust-lang.org/feed.xml")
            )
        );
        assert_eq!(newest.kind(), &Kind::FEED_ENTRY);
        assert_eq!(newest.project(), "Rust Blog");
        assert_eq!(newest.title(), "How to fund Rust contributors");
        assert_eq!(newest.version(), None);
        assert!(newest.body().starts_with("> TLDR:\n>\n> - To fund general maintenance, donate to the [Rust Foundation Maintainers Fund](https://github.com/sponsors/rustfoundation)"), "{}", newest.body());
        assert_eq!(
            newest.link("entry"),
            Some("https://blog.rust-lang.org/2026/10/26/how-to-fund-rust-contributors/")
        );
        assert_eq!(newest.occurred().to_string(), "2026-10-26T00:00:00Z");
        assert_eq!(polled.events[1].title(), "Announcing rustup 1.29.2");
        assert_eq!(polled.etag.as_deref(), Some("\"6ae08b67-18539\""));
        assert_eq!(
            polled.last_modified.as_deref(),
            Some("Tue, 27 Oct 2026 11:30:47 GMT")
        );
    }

    #[test]
    fn a_json_feed_s_items_become_events_with_their_id_url_title_html_and_date() {
        let notes = feed("https://notes.example/feed.json");
        let body = r#"{"version": "https://jsonfeed.org/version/1.1", "title": "Notes & more", "items": [
            {"id": "2", "url": "https://notes.example/2", "title": "Second  note",
             "content_html": "<p>Hello <b>there</b></p>", "date_published": "2026-10-31T12:00:00Z"},
            {"id": "1", "title": "<b>1</b> &amp; 2", "content_text": "*star* & <b>", "date_published": "2026-10-30T12:00:00Z"}
        ]}"#;
        let polled = notes.entries(&answer(200, body, true)).unwrap();
        let read: Vec<_> = polled
            .events
            .iter()
            .map(|event| {
                (
                    event.identity().as_str().to_owned(),
                    event.project().to_owned(),
                    event.title().to_owned(),
                    event.body().to_owned(),
                    event.link("entry").map(ToOwned::to_owned),
                    event.occurred().to_string(),
                )
            })
            .collect();
        assert_eq!(
            read,
            [
                (
                    format!("{}#2", base("https://notes.example/feed.json")),
                    "Notes & more".to_owned(),
                    "Second note".to_owned(),
                    "Hello **there**".to_owned(),
                    Some("https://notes.example/2".to_owned()),
                    "2026-10-31T12:00:00Z".to_owned(),
                ),
                (
                    format!("{}#1", base("https://notes.example/feed.json")),
                    "Notes & more".to_owned(),
                    "<b>1</b> &amp; 2".to_owned(),
                    "\\*star\\* & \\<b\\>".to_owned(),
                    None,
                    "2026-10-30T12:00:00Z".to_owned(),
                ),
            ]
        );
    }

    #[test]
    fn an_rss_2_feed_s_items_take_their_guid_and_pub_date() {
        let twir = feed("https://this-week-in-rust.org/rss.xml");
        let polled = twir.entries(&answer(200, RSS, true)).unwrap();
        assert_eq!(polled.events.len(), 4);
        let newest = &polled.events[0];
        assert_eq!(
            newest.identity().as_str(),
            format!(
                "{}#tag:this-week-in-rust.org,2026-10-28:/blog/2026/10/28/this-week-in-rust-675/",
                base("https://this-week-in-rust.org/rss.xml")
            )
        );
        assert_eq!(newest.project(), "This Week in Rust");
        assert_eq!(newest.title(), "This Week in Rust 675");
        assert_eq!(newest.occurred().to_string(), "2026-10-28T04:00:00Z");
        assert!(!newest.body().contains("<p>"));
    }

    #[test]
    fn an_rss_1_feed_s_items_take_their_about_and_a_bare_date() {
        let debian = feed("https://www.debian.org/News/news");
        let polled = debian.entries(&answer(200, RDF, true)).unwrap();
        assert_eq!(polled.events.len(), 6);
        let newest = &polled.events[0];
        let named = format!(
            "{}#https://www.debian.org/News/2026/20260912",
            base("https://www.debian.org/News/news")
        );
        assert_eq!(newest.identity().as_str(), named);
        assert_eq!(newest.project(), "Debian News");
        assert_eq!(newest.title(), "Updated Debian 13: 13.7 released");
        assert_eq!(newest.occurred().to_string(), "2026-09-12T00:00:00Z");
        assert!(
            newest.body().contains("(codename trixie)"),
            "{}",
            newest.body()
        );
        let moved = RDF.replace(
            "<link>https://www.debian.org/News/2026/20260912</link>",
            "<link>https://www.debian.org/News/2026/moved</link>",
        );
        assert_eq!(
            debian.entries(&answer(200, &moved, true)).unwrap().events[0]
                .identity()
                .as_str(),
            named
        );
    }

    #[test]
    fn an_entry_without_an_id_is_known_by_its_link_and_else_by_its_title_and_time() {
        let notes = feed("https://notes.example/rss");
        let named = base("https://notes.example/rss");
        let body = rss(
            "<item><title>Linked</title><link>https://notes.example/1</link><pubDate>Sat, 31 Oct 2026 12:00:00 +0000</pubDate></item>\
             <item><title>Bare</title><pubDate>2026-10-30T12:00:00Z</pubDate></item>\
             <item><title>Undated</title><guid>u</guid></item>",
        );
        let polled = notes.entries(&answer(200, &body, true)).unwrap();
        let found: Vec<(&str, String)> = polled
            .events
            .iter()
            .map(|event| (event.title(), event.identity().as_str().to_owned()))
            .collect();
        assert_eq!(
            found,
            [
                ("Undated", format!("{named}#u")),
                ("Linked", format!("{named}#https://notes.example/1")),
                (
                    "Bare",
                    format!("{named}#{}", digest("Bare\n2026-10-30T12:00:00Z"))
                ),
            ]
        );
        assert_eq!(
            polled.events[0].occurred().to_string(),
            "2026-11-01T04:01:25Z"
        );
        let undated = notes.entries(&answer(200, &body, false)).unwrap();
        assert_eq!(undated.events.len(), 2);
        let mut civil = answer(200, &body, false);
        civil
            .headers
            .push(("Date".to_owned(), "2026-11-01T04:01:25".to_owned()));
        assert_eq!(
            notes.entries(&civil).unwrap().events[0]
                .occurred()
                .to_string(),
            "2026-11-01T04:01:25Z"
        );
    }

    #[test]
    fn an_atom_entry_s_text_html_and_xhtml_each_read_as_written() {
        let notes = feed("https://notes.example/atom");
        let body = atom(
            "<entry><id>1</id><title type=\"html\">&lt;b&gt;Bold&lt;/b&gt; news</title><updated>2026-10-31T12:00:00Z</updated>\
               <link rel=\"self\" href=\"https://notes.example/self\"/><link href=\"https://notes.example/1\"/><link href=\"https://notes.example/other\"/>\
               <summary>not this</summary><content type=\"text\">1 &lt; 2 &amp; *star* &lt;b&gt;</content></entry>\
             <entry><id>2</id><title>Two</title><published>2026-10-30T12:00:00Z</published>\
               <content type=\"xhtml\"><div xmlns=\"http://www.w3.org/1999/xhtml\"><p>Hello <em>there</em></p></div></content></entry>\
             <entry><id>3</id><title></title><published>2026-10-29T12:00:00Z</published><link href=\"javascript:alert(1)\"/>\
               <summary type=\"html\">&lt;p&gt;Only &amp;mystery; a summary&lt;/p&gt;</summary></entry>",
        );
        let polled = notes.entries(&answer(200, &body, true)).unwrap();
        let first = &polled.events[0];
        assert_eq!(first.project(), "A & B");
        assert_eq!(first.title(), "Bold news");
        assert_eq!(first.body(), "1 \\< 2 & \\*star\\* \\<b\\>");
        assert_eq!(first.occurred().to_string(), "2026-10-31T12:00:00Z");
        assert_eq!(first.link("entry"), Some("https://notes.example/1"));
        assert_eq!(polled.events[1].body(), "Hello *there*");
        let third = &polled.events[2];
        assert_eq!(third.title(), "A & B");
        assert_eq!(third.body(), "Only &mystery; a summary");
        assert_eq!(third.link("entry"), None);
    }

    #[test]
    fn an_rss_item_prefers_its_full_content_and_keeps_cdata_as_written() {
        let notes = feed("https://notes.example/rss");
        let body = rss(
            "<item><guid>c</guid><title>T &#8211; x</title><description>short</description>\
             <content:encoded><![CDATA[<p>Full <a href=\"https://notes.example\">story</a></p>]]></content:encoded><media:encoded>not this</media:encoded>\
             <pubDate>Sat, 31 Oct 2026 12:00:00 GMT</pubDate></item>",
        );
        let polled = notes.entries(&answer(200, &body, true)).unwrap();
        assert_eq!(polled.events[0].title(), "T – x");
        assert_eq!(
            polled.events[0].body(),
            "Full [story](https://notes.example)"
        );
    }

    #[test]
    fn markup_inside_a_field_and_an_unknown_reference_are_read_as_text() {
        let notes = feed("https://notes.example/atom");
        let body = atom(
            "<subtitle>x &amp; y</subtitle><!-- a note --><entry><id>n</id><title>A &mystery; B</title><updated>2026-10-31T12:00:00Z</updated>\
             <summary type=\"html\"><p>raw <b>markup</b></p></summary><extra><id>ignored</id></extra></entry>",
        );
        let polled = notes.entries(&answer(200, &body, true)).unwrap();
        assert_eq!(polled.events[0].title(), "A &mystery; B");
        assert_eq!(polled.events[0].body(), "raw **markup**");
        assert_eq!(
            polled.events[0].identity().as_str(),
            format!("{}#n", base("https://notes.example/atom"))
        );
    }

    #[test]
    fn a_feed_at_no_web_address_reads_no_entries() {
        let nowhere = feed("");
        let body = "<rss><channel><item><guid>a</guid><title>A</title></item></channel></rss>";
        let refused = SourceError::Unreadable {
            what: "the feed",
            reason: "\"\" is not a web address".to_owned(),
        };
        assert_eq!(
            nowhere.entries(&answer(200, body, true)),
            Err(refused.clone())
        );
        assert_eq!(nowhere.request(None).err(), Some(refused));
    }

    #[test]
    fn a_feed_without_a_title_is_named_by_its_host() {
        let notes = feed("https://notes.example/rss");
        let body = "<rss><channel><item><guid>a</guid><title>A</title></item></channel></rss>";
        let polled = notes.entries(&answer(200, body, true)).unwrap();
        assert_eq!(polled.events[0].project(), "notes.example");
    }

    #[test]
    fn what_is_not_a_feed_or_not_an_answer_says_so() {
        let notes = feed("https://notes.example/rss");
        for body in ["<html><body/></html>", "", "not xml at all"] {
            assert_eq!(
                notes.entries(&answer(200, body, true)),
                Err(SourceError::Unreadable {
                    what: "the feed",
                    reason: "it is neither RSS, Atom nor JSON Feed".to_owned()
                }),
                "{body}"
            );
        }
        assert!(matches!(
            notes.entries(&answer(200, "<rss><channel></item></rss>", true)),
            Err(SourceError::Unreadable { .. })
        ));
        assert_eq!(
            notes.entries(&answer(503, "", true)),
            Err(SourceError::Answered {
                what: "the feed",
                status: 503
            })
        );
        let huge = format!("<rss>{}</rss>", " ".repeat(4_194_304));
        assert_eq!(
            notes.entries(&answer(200, &huge, true)),
            Err(SourceError::TooLarge {
                what: "the feed",
                limit: 4_194_304
            })
        );
        let padded = format!("<rss>{}</rss>", " ".repeat(4_194_304 - "<rss></rss>".len()));
        assert_eq!(
            notes
                .entries(&answer(200, &padded, true))
                .map(|polled| polled.events.len()),
            Ok(0)
        );
        assert!(Feed::unchanged(&answer(304, "", true)));
        assert!(!Feed::unchanged(&answer(200, "", true)));
    }

    #[test]
    fn a_feed_not_in_utf_8_nested_too_deep_or_of_unreadable_json_is_refused() {
        let notes = feed("https://notes.example/feed");
        let unreadable = |reason: &str| {
            Err(SourceError::Unreadable {
                what: "the feed",
                reason: reason.to_owned(),
            })
        };
        assert_eq!(
            notes.entries(&answer(200, "{ not json", true)),
            unreadable("its JSON cannot be read at line 1")
        );
        let mut latin = answer(200, "", true);
        latin.body = b"<rss><channel><title>\xff</title></channel></rss>".to_vec();
        assert_eq!(
            notes.entries(&latin),
            unreadable("it is not written in UTF-8")
        );
        let deep = format!("<rss>{}{}</rss>", "<a>".repeat(128), "</a>".repeat(128));
        assert_eq!(
            notes.entries(&answer(200, &deep, true)),
            unreadable("it nests more than 128 deep")
        );
        assert_eq!(
            notes.entries(&answer(200, "<rss><channel></item></rss>", true)),
            unreadable("its XML cannot be read at line 1")
        );
    }

    #[test]
    fn the_feed_is_asked_for_conditionally_at_its_own_url() {
        let notes = feed(" https://notes.example/rss ");
        assert_eq!(notes.api(), "https://notes.example/rss");
        let cursor = Cursor {
            seen: Vec::new(),
            etag: Some("\"a\"".to_owned()),
            last_modified: Some(DATE.to_owned()),
            project: None,
            ..Cursor::default()
        };
        assert_eq!(
            unversioned(&notes.request(Some(&cursor)).unwrap().to_string()),
            [
                "GET https://notes.example/rss",
                "Accept: application/atom+xml, application/rss+xml, application/feed+json, application/xml;q=0.9, text/xml;q=0.9, application/json;q=0.9, */*;q=0.1",
                "User-Agent: herald/«version» (+https://github.com/nightworksio/herald)",
                "If-None-Match: \"a\"",
                "If-Modified-Since: Sun, 01 Nov 2026 04:01:25 GMT",
            ]
            .join("\n")
        );
        assert_eq!(notes.request(None).unwrap().headers.len(), 2);
        assert_eq!(notes.request(None).unwrap().most, herald_wire::PARSE_LIMIT);
    }

    #[test]
    fn a_feed_claims_its_host_as_the_project_it_names_without_a_title() {
        use herald_kinds::SourceConfig;
        let options = |url: &str| FeedOptions {
            url: url.into(),
            ..FeedOptions::default()
        };
        assert_eq!(
            options("https://blog.rust-lang.org/feed.xml").projects(),
            ["blog.rust-lang.org"]
        );
        assert_eq!(options("not a url").projects(), ["not a url"]);
    }

    fn private(url: &str) -> Feed {
        guarding(url, None)
    }

    fn guarding(url: &str, guard_path: Option<bool>) -> Feed {
        let options = FeedOptions {
            guard_path,
            ..toml::from_str("url = { secret = \"PRIVATE_FEED\" }").unwrap()
        };
        Feed::of(
            &options,
            Some(herald_ports::Secret::new("PRIVATE_FEED", url)),
        )
    }

    #[test]
    fn a_feed_read_from_a_secret_whose_url_holds_a_short_part_names_its_entries_by_digests_and_links_origins_alone()
     {
        let url = "https://me:pw@github.com/me.private.atom?token=hunter2&format=atom";
        let held = private(url);
        let body = atom(
            "<entry><id>tag:github.com,2008:PushEvent/1</id><title>Pushed</title><updated>2026-10-31T12:00:00Z</updated>\
               <link href=\"https://github.com/me/repo/compare/a...b\"/></entry>\
             <entry><id>2</id><title></title><updated>2026-10-30T12:00:00Z</updated>\
               <link href=\"https://github.com/me/repo?token=hunter2\"/></entry>\
             <entry><title>Third</title><updated>2026-10-29T12:00:00Z</updated>\
               <link href=\"https://me:pw@github.com/me/x\"/></entry>\
             <entry><id>4</id><title>Fourth</title><updated>2026-10-28T12:00:00Z</updated>\
               <link href=\"https://github.com/me.private.atom?token=hunter2&amp;format=atom&amp;page=2\"/></entry>\
             <entry><id>5</id><title>Fifth</title><updated>2026-10-27T12:00:00Z</updated>\
               <link href=\"https://elsewhere.example/?format=atom\"/></entry>\
             <entry><id>6</id><title>Sixth</title><updated>2026-10-26T12:00:00Z</updated>\
               <link href=\"https://proxy.example/https://me:pw@github.com/me.private.atom?token=hunter2&amp;format=atom\"/></entry>",
        );
        let polled = held.entries(&answer(200, &body, true)).unwrap();
        let named = format!("github.com/feed/{}", digest(url));
        let shown: Vec<(String, &str, Option<&str>)> = polled
            .events
            .iter()
            .map(|event| {
                (
                    event.identity().as_str().to_owned(),
                    event.title(),
                    event.link("entry"),
                )
            })
            .collect();
        assert_eq!(
            shown,
            [
                (
                    format!("{named}#{}", digest("tag:github.com,2008:PushEvent/1")),
                    "https://github.com",
                    Some("https://github.com")
                ),
                (
                    format!("{named}#{}", digest("2")),
                    "https://github.com",
                    Some("https://github.com")
                ),
                (
                    format!("{named}#{}", digest("https://me:pw@github.com/me/x")),
                    "https://github.com",
                    Some("https://github.com")
                ),
                (
                    format!("{named}#{}", digest("4")),
                    "https://github.com",
                    Some("https://github.com")
                ),
                (
                    format!("{named}#{}", digest("5")),
                    "https://elsewhere.example",
                    Some("https://elsewhere.example")
                ),
                (
                    format!("{named}#{}", digest("6")),
                    "https://proxy.example",
                    Some("https://proxy.example")
                ),
            ]
        );
        for event in &polled.events {
            let written = format!("{event:?}");
            assert!(
                !written.contains("hunter2") && !written.contains("pw@"),
                "{written}"
            );
        }
        assert_eq!(held.api(), "https://github.com");
        assert!(!format!("{held:?}").contains("hunter2"));
    }

    /// The links, titles and bodies the entries of a feed read from a secret
    /// holding `url` show, of entries each linking one of `links`.
    fn guarded(url: &str, links: &[&str]) -> Vec<(String, String, Option<String>)> {
        let mut entries = String::new();
        for (at, link) in links.iter().enumerate() {
            write!(
                entries,
                "<entry><id>{at}</id><title>Entry {at}</title><published>2026-10-31T12:00:00Z</published>\
                 <content type=\"text\">Body {at}</content><link href=\"{}\"/></entry>",
                link.replace('&', "&amp;")
            )
            .unwrap();
        }
        let polled = private(url)
            .entries(&answer(200, &atom(&entries), true))
            .unwrap();
        polled
            .events
            .iter()
            .map(|event| {
                (
                    event.title().to_owned(),
                    event.body().to_owned(),
                    event.link("entry").map(ToOwned::to_owned),
                )
            })
            .collect()
    }

    #[test]
    fn a_link_holding_any_part_of_a_secret_feed_s_url_anywhere_however_written_shows_its_origin_alone()
     {
        let url =
            "https://someone-long:longpassword1@github.com/me.private.atom?token=hunter2hunter2";
        let links = [
            "https://github.com/me/repo/compare/a...b",
            "https://github.com/me?t=xxhunter2hunter2yy",
            "https://github.com/hunter2hunter2/x",
            "https://github.com/me#hunter2hunter2",
            "https://github.com/me?t=hunter2%68unter2",
            "https://github.com/me?t=HUNTER2%68unter2",
            "https://x:longpassword1@github.com/me",
            "https://someone-long:other@github.com/me",
            "https://someone%2Dlong@github.com/me",
            "https://hunter2hunter2.example/me",
            "https://elsewhere.example/?token=hunter2hunter2",
        ];
        let origin = |link: &str| Some(link.to_owned());
        let shown: Vec<Option<String>> = guarded(url, &links)
            .into_iter()
            .map(|(_, _, link)| link)
            .collect();
        assert_eq!(
            shown,
            [
                origin("https://github.com/me/repo/compare/a...b"),
                origin("https://github.com"),
                origin("https://github.com"),
                origin("https://github.com"),
                origin("https://github.com"),
                origin("https://github.com"),
                origin("https://github.com"),
                origin("https://github.com"),
                origin("https://github.com"),
                None,
                origin("https://elsewhere.example"),
            ]
        );
        let written = "https://GitHub.com:443/feeds/abcdefgh12345.atom";
        let proxied = [
            "https://proxy.example/?u=https://github.com/feeds/abcdefgh12345.atom",
            "https://proxy.example/https://github.com/feeds/other.atom",
            "https://github.com/x/ABCDEFGH12345",
            "https://github.com/x/abcdefgh%312345.html",
            "https://github.com/feeds/news",
        ];
        assert_eq!(
            guarded(written, &proxied),
            [
                (
                    "Entry 0".to_owned(),
                    "Body 0".to_owned(),
                    origin("https://proxy.example")
                ),
                (
                    "Entry 1".to_owned(),
                    "Body 1".to_owned(),
                    origin("https://proxy.example/https://github.com/feeds/other.atom")
                ),
                (
                    "Entry 2".to_owned(),
                    "Body 2".to_owned(),
                    origin("https://github.com")
                ),
                (
                    "Entry 3".to_owned(),
                    "Body 3".to_owned(),
                    origin("https://github.com")
                ),
                (
                    "Entry 4".to_owned(),
                    "Body 4".to_owned(),
                    origin("https://github.com/feeds/news")
                ),
            ]
        );
        assert_eq!(
            guarded(
                url,
                &[
                    "https://proxy.example/?u=https%3A%2F%2Fgithub.com%2Fme.private.atom%3Ftoken%3Dhunter2hunter2"
                ]
            ),
            [(
                "Entry 0".to_owned(),
                "Body 0".to_owned(),
                origin("https://proxy.example")
            )]
        );
    }

    #[test]
    fn an_entry_s_time_is_fixed_where_it_was_published_and_not_where_it_was_only_changed() {
        let body = atom(
            "<entry><id>1</id><title>A</title><published>2026-10-31T12:00:00Z</published></entry>\
             <entry><id>2</id><title>B</title><updated>2026-10-30T12:00:00Z</updated></entry>",
        );
        let polled = feed("https://notes.example/atom")
            .entries(&answer(200, &body, true))
            .unwrap();
        let fixed: Vec<bool> = polled.events.iter().map(Event::fixed_time).collect();
        assert_eq!(fixed, [true, false]);
    }

    #[test]
    fn a_feed_whose_secret_url_holds_a_short_part_shows_no_title_or_body_and_links_origins() {
        let url = "https://github.com/me.private.atom?format=atom&token=hunter2hunter2";
        assert_eq!(
            guarded(url, &["https://github.com/me/repo"]),
            [(
                "https://github.com".to_owned(),
                String::new(),
                Some("https://github.com".to_owned())
            )]
        );
        let titled = "<feed xmlns=\"http://www.w3.org/2005/Atom\"><title>Feed of hunter2hunter2</title>\
             <entry><id>1</id><title>T</title><published>2026-10-31T12:00:00Z</published></entry></feed>";
        let polled = private("https://github.com/me.private.atom?token=hunter2hunter2")
            .entries(&answer(200, titled, true))
            .unwrap();
        assert_eq!(polled.events[0].project(), "github.com");
    }

    #[test]
    fn every_query_name_and_value_and_the_fragment_of_a_secret_feed_s_url_are_guarded() {
        let url =
            "https://feed.example/a.atom?abcdefgh12345=longvalue1&bare-key-long#fragment-long";
        let links = [
            "https://feed.example/x/abcdefgh12345",
            "https://feed.example/x?longvalue1",
            "https://feed.example/x/bare-key-long",
            "https://feed.example/x#fragment%2Dlong",
            "https://feed.example/x/plain",
        ];
        let shown: Vec<Option<String>> = guarded(url, &links)
            .into_iter()
            .map(|(_, _, link)| link)
            .collect();
        let origin = Some("https://feed.example".to_owned());
        assert_eq!(
            shown,
            [
                origin.clone(),
                origin.clone(),
                origin.clone(),
                origin,
                Some("https://feed.example/x/plain".to_owned())
            ]
        );
        assert_eq!(
            guarded(
                "https://feed.example/a.atom?token=hunter2hunter2&x",
                &["https://feed.example/x/plain"]
            ),
            [("feed.example".to_owned(), String::new(), None)]
        );
        for short in [
            "https://feed.example/a.atom?token=hunter2hunter2&q",
            "https://feed.example/a.atom?token=hunter2hunter2#top",
            "https://me@feed.example/a.atom?token=hunter2hunter2",
            "https://feed.example/a.atom?token=hunter2hunter2&page=2",
        ] {
            assert_eq!(
                guarded(short, &["https://feed.example/x/plain"]),
                [(
                    "https://feed.example".to_owned(),
                    String::new(),
                    Some("https://feed.example".to_owned())
                )],
                "{short}"
            );
        }
        assert_eq!(
            guarded(
                "https://feed.example/a.atom?token=hunter2hunter2&format=atomfeed",
                &["https://feed.example/token/format"]
            ),
            [(
                "Entry 0".to_owned(),
                "Body 0".to_owned(),
                Some("https://feed.example/token/format".to_owned())
            )]
        );
    }

    /// The title and link of the one entry of a feed read from a secret
    /// holding `url`, titled `title` and linking `link`.
    fn entitled(url: &str, title: &str, link: &str) -> (String, Option<String>) {
        entitled_guarding((url, None), title, link)
    }

    fn entitled_guarding(
        (url, guard_path): (&str, Option<bool>),
        title: &str,
        link: &str,
    ) -> (String, Option<String>) {
        let entry = format!(
            "<entry><id>1</id><title>{title}</title><published>2026-10-31T12:00:00Z</published>\
             <link href=\"{link}\"/></entry>"
        );
        let polled = guarding(url, guard_path)
            .entries(&answer(200, &atom(&entry), true))
            .unwrap();
        let event = &polled.events[0];
        (
            event.title().to_owned(),
            event.link("entry").map(ToOwned::to_owned),
        )
    }

    #[test]
    fn a_secret_feed_s_path_is_guarded_whole_unless_guard_path_says_it_is_only_the_address() {
        let shown = |title: &str, link: &str| (title.to_owned(), Some(link.to_owned()));
        let lab = "https://gitlab.com/gitlab-org/gitlab-runner.atom?feed_token=feedtoken-feedtoken-feedtoken";
        let commented = "Someone commented on merge request !8090 at GitLab.org / gitlab-runner";
        let noted = "https://gitlab.com/gitlab-org/gitlab-runner/-/merge_requests/8090#note_1";
        assert_eq!(
            entitled_guarding((lab, Some(false)), commented, noted),
            shown(commented, noted)
        );
        assert_eq!(
            entitled(lab, commented, noted),
            (
                "https://gitlab.com".to_owned(),
                Some("https://gitlab.com".to_owned())
            )
        );
        assert_eq!(
            entitled_guarding((lab, Some(true)), commented, noted),
            entitled(lab, commented, noted)
        );
        let hub = "https://github.com/octocat.private.atom?token=hubtokenhubtoken";
        let pushed = "octocat pushed to octocat/hello-world";
        let commit = "https://github.com/octocat/hello-world/commit/abc";
        for guard_path in [None, Some(false)] {
            assert_eq!(
                entitled_guarding((hub, guard_path), pushed, commit),
                shown(pushed, commit)
            );
        }
        let pathed = "https://feeds.example/feeds/secretpath.atom";
        assert_eq!(
            entitled(pathed, "Item", "https://feeds.example/x/secretpath"),
            ("Item".to_owned(), Some("https://feeds.example".to_owned()))
        );
        assert_eq!(
            entitled(pathed, "About secretpath", "https://feeds.example/item"),
            (
                "https://feeds.example/item".to_owned(),
                Some("https://feeds.example/item".to_owned())
            )
        );
        assert_eq!(
            entitled(pathed, "Feeds", "https://feeds.example/feeds/item"),
            shown("Feeds", "https://feeds.example/feeds/item")
        );
        assert_eq!(
            entitled_guarding(
                (pathed, Some(false)),
                "Item",
                "https://feeds.example/x/secretpath"
            ),
            shown("Item", "https://feeds.example/x/secretpath")
        );
    }

    #[test]
    fn a_token_shaped_part_of_a_secret_feed_s_path_is_guarded_where_the_path_is_only_its_address() {
        let origin = |host: &str| ("Item".to_owned(), Some(host.to_owned()));
        let entitled =
            |url: &str, title: &str, link: &str| entitled_guarding((url, Some(false)), title, link);
        let beside = "https://feeds.example/k7Gq2LmZp9/news.atom?token=hunter2hunter2";
        assert_eq!(
            entitled(beside, "Item", "https://feeds.example/k7Gq2LmZp9"),
            origin("https://feeds.example")
        );
        assert_eq!(
            entitled(beside, "Item", "https://feeds.example/news/item"),
            (
                "Item".to_owned(),
                Some("https://feeds.example/news/item".to_owned())
            )
        );
        let dotted = "https://feeds.example/a1b2c3d4e5.v1.atom?token=hunter2hunter2";
        assert_eq!(
            entitled(dotted, "Item", "https://feeds.example/x/a1b2c3d4e5"),
            origin("https://feeds.example")
        );
        let project =
            "https://gitlab.com/g/project2024.atom?feed_token=feedtoken-feedtoken-feedtoken";
        assert_eq!(
            entitled(
                project,
                "Item",
                "https://gitlab.com/g/project2024/-/issues/1"
            ),
            origin("https://gitlab.com")
        );
    }

    #[test]
    fn every_dot_prefix_of_a_segment_of_a_secret_feed_s_lone_path_is_guarded() {
        let url = "https://feeds.example/feeds/abcdefgh.k.atom";
        for link in [
            "https://feeds.example/x/abcdefgh",
            "https://feeds.example/x/abcdefgh.k",
            "https://feeds.example/x/abcdefgh.k.atom",
        ] {
            assert_eq!(
                entitled(url, "Item", link),
                ("Item".to_owned(), Some("https://feeds.example".to_owned())),
                "{link}"
            );
        }
    }

    #[test]
    fn the_doctor_notes_a_query_credential_beside_a_path_guarded_whole_by_default() {
        let lab = "https://gitlab.com/g/r.atom?feed_token=feedtoken-feedtoken-feedtoken";
        let note = guarding(lab, None).path_note().unwrap();
        assert!(note.starts_with("the URL the secret PRIVATE_FEED holds carries a credential in its query, and guard_path is not set"), "{note}");
        assert!(!note.contains("glft"), "{note}");
        assert_eq!(guarding(lab, Some(true)).path_note(), None);
        assert_eq!(guarding(lab, Some(false)).path_note(), None);
        assert_eq!(
            guarding("https://feeds.example/feeds/secretpath.atom", None).path_note(),
            None
        );
        assert_eq!(feed(lab).path_note(), None);
        let plain = FeedOptions {
            url: "https://feeds.example/a.atom".into(),
            guard_path: Some(false),
            ..FeedOptions::default()
        };
        assert_eq!(
            plain.check(),
            Err("guard_path guards the path of a URL a secret holds, and url is written in the config; remove guard_path, or give url as { secret = \"NAME\" }".to_owned())
        );
    }

    #[test]
    fn a_title_or_body_holding_a_part_of_a_secret_feed_s_url_is_not_shown() {
        let url = "https://github.com/me.private.atom?token=hunter2hunter2";
        let entries = "<entry><id>1</id><title>Token hunter2hunter2</title><published>2026-10-31T12:00:00Z</published>\
             <content type=\"text\">See hunter2%68unter2</content><link href=\"https://github.com/me\"/></entry>";
        let polled = private(url)
            .entries(&answer(200, &atom(entries), true))
            .unwrap();
        let event = &polled.events[0];
        assert_eq!(
            (event.title(), event.body(), event.link("entry")),
            ("https://github.com/me", "", Some("https://github.com/me"))
        );
    }

    #[test]
    fn a_feed_polled_after_its_entries_took_their_feed_s_url_renames_each_it_had_seen() {
        let url = "https://notes.example/feed.xml?token=hunter2hunter2";
        let body = rss(
            "<item><guid>new</guid><title>New</title><pubDate>2026-10-31T12:00:00Z</pubDate></item>\
             <item><guid>old</guid><title>Old</title><pubDate>2026-10-30T12:00:00Z</pubDate></item>\
             <item><title>Bare</title><pubDate>2026-10-29T12:00:00Z</pubDate></item>",
        );
        let undated = digest("Bare\n2026-10-29T12:00:00Z");
        let before = |named: &str| herald_core::Identity::new(format!("{url}#{named}"));
        let cursor = Cursor {
            seen: vec![before("old"), before(&undated)],
            ..Cursor::default()
        };
        let written: fn(&str) -> String = ToOwned::to_owned;
        let digested: fn(&str) -> String = digest;
        for (located, entry) in [(feed(url), written), (private(url), digested)] {
            let opening = base(url);
            let polled = located
                .entries_since(&answer(200, &body, true), Some(&cursor))
                .unwrap();
            let now =
                |named: &str| herald_core::Identity::new(format!("{opening}#{}", entry(named)));
            assert_eq!(
                polled.renamed,
                std::collections::BTreeMap::from([
                    (before("old"), now("old")),
                    (before(&undated), now(&undated)),
                ])
            );
            let renamed = cursor.renaming(&polled.renamed);
            let fresh = herald_core::fresh(
                Some(&renamed),
                polled.events.clone(),
                (0, &std::collections::BTreeSet::new()),
            );
            assert_eq!(
                fresh
                    .iter()
                    .map(herald_core::Event::title)
                    .collect::<Vec<_>>(),
                ["New"]
            );
            let next = renamed.advanced(&polled, 500);
            assert!(
                next.seen
                    .iter()
                    .all(|identity| !identity.as_str().contains("hunter2"))
            );
            assert_eq!(next.seen.len(), 3);
            assert_eq!(
                located
                    .entries(&answer(200, &body, true))
                    .unwrap()
                    .renamed
                    .len(),
                0
            );
        }
    }

    proptest! {
        #[test]
        fn any_bytes_are_entries_or_an_error(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
            let response = Response { status: 200, headers: Vec::new(), body: bytes };
            let _ = feed("https://notes.example/rss").entries(&response);
        }

        #[test]
        fn an_item_s_guid_is_its_identity(guid in "[a-z0-9:/.-]{1,24}") {
            let body = rss(&format!("<item><guid>{guid}</guid><title>t</title><pubDate>2026-10-30T12:00:00Z</pubDate></item>"));
            let polled = feed("https://notes.example/rss").entries(&answer(200, &body, true)).unwrap();
            prop_assert_eq!(polled.events[0].identity().as_str(), format!("{}#{guid}", base("https://notes.example/rss")));
        }
    }
}
