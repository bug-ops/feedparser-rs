#![expect(missing_docs, reason = "integration test")]

use feedparser_rs::{TextType, parse};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn summary_of(description: &str) -> Result<String, Box<dyn std::error::Error>> {
    let xml = format!(
        "<rss version=\"2.0\"><channel><item><description>{description}</description></item></channel></rss>"
    );
    let feed = parse(xml.as_bytes())?;
    let entry = feed.entries.first().ok_or("no entry")?;
    Ok(entry.summary.clone().ok_or("no summary")?)
}

#[test]
fn references_read_the_same_on_both_sides_of_a_child() -> TestResult {
    assert_eq!(
        summary_of("A&nbsp;B <b>x</b> C&nbsp;D")?,
        "A&nbsp;B <b>x</b> C&nbsp;D"
    );
    assert_eq!(
        summary_of("1 &lt; 2 &amp; <b>x</b>")?,
        "1 &lt; 2 &amp; <b>x</b>"
    );
    Ok(())
}

#[test]
fn cdata_next_to_a_child_stays_html() -> TestResult {
    assert_eq!(summary_of("<![CDATA[<p>Hi</p>]]><br/>")?, "<p>Hi</p><br>");
    assert_eq!(summary_of("<br/><![CDATA[<p>Hi</p>]]>")?, "<br><p>Hi</p>");
    assert_eq!(summary_of("a<![CDATA[<i>b</i>]]>c<br/>")?, "a<i>b</i>c<br>");
    Ok(())
}

#[test]
fn cdata_next_to_a_child_is_still_sanitized() -> TestResult {
    let payload = "<![CDATA[<img src=x onerror=alert(1)><script>alert(2)</script>]]>";
    for description in [format!("{payload}<br/>"), format!("<br/>{payload}")] {
        let summary = summary_of(&description)?;
        assert!(!summary.contains("onerror"), "{summary}");
        assert!(!summary.contains("script"), "{summary}");
    }
    for kind in ["", " type=\"text\"", " type=\"html\"", " type=\"xhtml\""] {
        for body in [format!("{payload}<br/>"), format!("<br/>{payload}")] {
            let xml = format!(
                "<feed xmlns=\"http://www.w3.org/2005/Atom\"><entry><title{kind}>{body}</title>\
                 <summary{kind}>{body}</summary><content{kind}>{body}</content></entry></feed>"
            );
            let feed = parse(xml.as_bytes())?;
            let entry = feed.entries.first().ok_or("no entry")?;
            let values = [
                entry.title.as_deref(),
                entry.summary.as_deref(),
                entry.content.first().map(|c| c.value.as_str()),
            ];
            for value in values.into_iter().flatten() {
                assert!(!value.contains("<script"), "{kind} {value}");
                assert!(!value.contains("<img src=\"x\" onerror"), "{kind} {value}");
                assert!(!value.contains("<img src=x onerror"), "{kind} {value}");
            }
        }
    }
    Ok(())
}

#[test]
fn cdata_in_a_text_construct_stays_literal() -> TestResult {
    let xml = "<feed xmlns=\"http://www.w3.org/2005/Atom\"><entry>\
               <title type=\"text\"><![CDATA[a <b>]]><br/></title></entry></feed>";
    let feed = parse(xml.as_bytes())?;
    let entry = feed.entries.first().ok_or("no entry")?;
    assert_eq!(entry.title.as_deref(), Some("a &lt;b&gt;<br>"));
    assert_eq!(
        entry.title_detail.as_ref().map(|d| &d.content_type),
        Some(&TextType::Xhtml)
    );
    Ok(())
}

#[test]
fn markup_prefix_respects_the_text_limit() -> TestResult {
    let mut limits = feedparser_rs::ParserLimits::default();
    limits.max_text_length = 10;
    for body in ["<![CDATA[aaaaaaaaaaaaaaaaaaaa]]><br/>", "&nbsp;&nbsp;<br/>"] {
        let xml = format!(
            "<rss version=\"2.0\"><channel><item><description>{body}</description></item></channel></rss>"
        );
        let feed = feedparser_rs::parse_with_limits(xml.as_bytes(), limits)?;
        let summary = feed
            .entries
            .first()
            .and_then(|e| e.summary.clone())
            .ok_or("no summary")?;
        assert!(feed.bozo, "{body}");
        assert!(!summary.contains("<br"), "{summary}");
    }
    Ok(())
}

#[test]
fn near_miss_rss10_namespaces_keep_their_items() -> TestResult {
    for uri in [
        "http://purl.org/rss/1.0",
        "https://purl.org/rss/1.0/",
        "http://my.netscape.com/rdf/simple/0.9",
    ] {
        let xml = format!(
            "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" xmlns:rss=\"{uri}\">\
             <rss:item><rss:title>A</rss:title></rss:item></rdf:RDF>"
        );
        let feed = parse(xml.as_bytes())?;
        assert_eq!(feed.entries.len(), 1, "{uri}");
    }
    Ok(())
}

#[test]
fn an_xml_error_is_not_reported_as_truncation() -> TestResult {
    for xml in [
        "<rss version=\"2.0\"><channel><title>t</title><item><title>a</title></item><!-- open",
        "<feed xmlns=\"http://www.w3.org/2005/Atom\"><entry><title>a</title></entry><!-- open",
        "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><item><title>a</title></item><!-- open",
    ] {
        let feed = parse(xml.as_bytes())?;
        assert!(feed.bozo);
        let reason = feed.bozo_exception.unwrap_or_default();
        assert!(!reason.contains("truncated or has"), "{reason}");
    }
    Ok(())
}

#[test]
fn a_cut_never_leaves_a_partial_tag_or_reference() -> TestResult {
    let bodies = [
        "hi<b>x</b> tail tail",
        "a&amp;<b>x</b>",
        "ab&nbsp;&nbsp;<i title=\"t\">y</i>",
        "<br/><![CDATA[<em>long</em> &amp; more]]>",
        "<![CDATA[<strong>long</strong>]]><br/>",
    ];
    for body in bodies {
        for limit in 1..40 {
            let mut limits = feedparser_rs::ParserLimits::default();
            limits.max_text_length = limit;
            let xml = format!(
                "<rss version=\"2.0\"><channel><item><description>{body}</description></item></channel></rss>"
            );
            let feed = feedparser_rs::parse_with_limits(xml.as_bytes(), limits)?;
            let Some(summary) = feed.entries.first().and_then(|e| e.summary.as_deref()) else {
                continue;
            };
            for fragment in [
                "&lt;b", "&lt;/", "&lt;i", "&lt;e", "&lt;s", "&amp;n", "&amp;a",
            ] {
                assert!(!summary.contains(fragment), "{body} at {limit}: {summary}");
            }
            assert!(!summary.ends_with("&lt;"), "{body} at {limit}: {summary}");
        }
    }
    Ok(())
}

#[test]
fn source_title_follows_its_declared_type() -> TestResult {
    let title_of = |kind: &str| -> Result<String, Box<dyn std::error::Error>> {
        let xml = format!(
            "<feed xmlns=\"http://www.w3.org/2005/Atom\"><entry><source>\
             <title{kind}><![CDATA[<i>x</i>]]><b>y</b></title></source></entry></feed>"
        );
        let feed = parse(xml.as_bytes())?;
        let source = feed.entries.first().and_then(|e| e.source.as_ref());
        Ok(source.and_then(|s| s.title.clone()).ok_or("no title")?)
    };
    assert_eq!(title_of(" type=\"text\"")?, "&lt;i&gt;x&lt;/i&gt;<b>y</b>");
    assert_eq!(title_of(" type=\"html\"")?, "<i>x</i><b>y</b>");
    assert_eq!(title_of("")?, "<i>x</i><b>y</b>");
    Ok(())
}
