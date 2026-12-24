//! The JSON documents, and the caps that bound them.

use std::fmt::Write as _;
use std::net::{IpAddr, Ipv6Addr};

use feedparser_rs::http::{FetchError, validate_url};
use feedparser_rs::{Entry, ParsedFeed, SsrfRejection};
use serde::Serialize;

use crate::error::{CliError, ErrorCode};
use crate::id::{EntryId, entry_ids};
use crate::text::{body, clean, cut, plain_text, title_line};

/// Largest document printed, the newline included.
const MAX_DOCUMENT_BYTES: usize = 65_536;
/// Characters of a title or of `bozo_exception`.
const MAX_TITLE_CHARS: usize = 300;
const MAX_MESSAGE_CHARS: usize = 500;
const MAX_LINK_BYTES: usize = 2048;
const MAX_ETAG_BYTES: usize = 1024;
const MAX_MODIFIED_BYTES: usize = 64;

#[derive(Serialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent members of the JSON document fixed by FR-005"
)]
struct FetchDocument {
    ok: bool,
    title: Option<String>,
    link: Option<String>,
    bozo: bool,
    bozo_exception: Option<String>,
    status: Option<u16>,
    href: Option<String>,
    etag: Option<String>,
    modified: Option<String>,
    not_modified: bool,
    total_entries: Option<usize>,
    truncated: bool,
    entries: Vec<EntrySummary>,
}

#[derive(Serialize)]
struct EntrySummary {
    id: String,
    title: Option<String>,
    link: Option<String>,
    published: Option<String>,
}

#[derive(Serialize)]
struct ShowDocument {
    ok: bool,
    #[serde(flatten)]
    entry: EntrySummary,
    bozo: bool,
    text: Option<String>,
    total_chars: usize,
    truncated: bool,
}

#[derive(Serialize)]
struct FailureDocument {
    ok: bool,
    error: Failure,
}

#[derive(Serialize)]
struct Failure {
    code: ErrorCode,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<u16>,
}

/// The `fetch` document: up to `limit` entries, fewer when they would not fit.
pub fn fetch(feed: &ParsedFeed, limit: usize) -> Result<String, CliError> {
    let not_modified = feed.status == Some(304);
    if !not_modified {
        check_extractable(feed)?;
    }
    let total = feed.entries.len();
    let entries: Vec<_> = feed
        .entries
        .iter()
        .zip(entry_ids(&feed.entries))
        .take(limit)
        .map(|(entry, id)| summary(entry, id))
        .collect();
    let mut document = FetchDocument {
        ok: true,
        title: title(feed.feed.title.as_deref(), feed.feed.title_detail.as_ref()),
        link: link(feed.feed.link.as_deref()),
        bozo: feed.bozo,
        bozo_exception: reason(feed),
        status: feed.status,
        href: link(feed.href.as_deref()),
        etag: validator(feed.etag.as_deref(), MAX_ETAG_BYTES),
        modified: validator(feed.modified.as_deref(), MAX_MODIFIED_BYTES),
        not_modified,
        total_entries: (!not_modified).then_some(total),
        truncated: entries.len() < total,
        entries,
    };
    loop {
        let line = render(&document);
        if line.len() <= MAX_DOCUMENT_BYTES || document.entries.pop().is_none() {
            return Ok(line);
        }
        document.truncated = true;
    }
}

/// The `show` document of the first entry with `id`, its text cut to `max_chars` characters.
pub fn show(feed: &ParsedFeed, id: &str, max_chars: usize) -> Result<String, CliError> {
    check_extractable(feed)?;
    let (entry, found) = feed
        .entries
        .iter()
        .zip(entry_ids(&feed.entries))
        .find(|(_, candidate)| candidate.to_string() == id)
        .ok_or_else(|| CliError::EntryNotFound(id.to_string()))?;
    let full = body(entry).map(|(value, markup)| plain_text(value, markup));
    let total_chars = full.as_deref().map_or(0, |text| text.chars().count());
    let mut document = ShowDocument {
        ok: true,
        entry: summary(entry, found),
        bozo: feed.bozo,
        text: full.map(|text| text.chars().take(max_chars).collect()),
        total_chars,
        truncated: total_chars > max_chars,
    };
    loop {
        let line = render(&document);
        let excess = line.len().saturating_sub(MAX_DOCUMENT_BYTES);
        match &mut document.text {
            // Each character takes at least one byte, so this many are enough to drop.
            Some(text) if excess > 0 && !text.is_empty() => {
                let keep = text.chars().count().saturating_sub(excess);
                *text = text.chars().take(keep).collect();
                document.truncated = true;
            }
            _ => return Ok(line),
        }
    }
}

/// The failure document of `error`.
pub fn failure(error: &CliError) -> String {
    render(&FailureDocument {
        ok: false,
        error: Failure {
            code: error.code(),
            message: cut(clean(&error.message()), MAX_MESSAGE_CHARS),
            status: error.status(),
        },
    })
}

/// A document with `bozo` and nothing in it, such as an HTML page, is a failure.
fn check_extractable(feed: &ParsedFeed) -> Result<(), CliError> {
    if feed.bozo && feed.entries.is_empty() && feed.feed.title.is_none() && feed.feed.link.is_none()
    {
        return Err(CliError::NothingExtractable(reason(feed)));
    }
    Ok(())
}

fn summary(entry: &Entry, id: EntryId) -> EntrySummary {
    EntrySummary {
        id: id.to_string(),
        title: title(entry.title.as_deref(), entry.title_detail.as_ref()),
        link: link(entry.link.as_deref()),
        published: entry
            .published
            .or(entry.updated)
            .map(|date| date.to_string()),
    }
}

fn title(value: Option<&str>, detail: Option<&feedparser_rs::TextConstruct>) -> Option<String> {
    title_line(value, detail).map(|title| cut(title, MAX_TITLE_CHARS))
}

fn reason(feed: &ParsedFeed) -> Option<String> {
    feed.bozo_exception
        .as_deref()
        .map(|reason| cut(clean(reason), MAX_TITLE_CHARS))
}

/// A link to print, only when the host it names, if any, is one the library accepts. It is
/// dropped rather than cut: a shortened URL would point elsewhere.
fn link(value: Option<&str>) -> Option<String> {
    // As a URL parser reads it, so that the scheme is seen.
    let mut read = clean(value?);
    read.retain(|c| !matches!(c, '\t' | '\n'));
    let read = read.trim_matches(' ');
    let printed = if is_web(read) {
        web_link(read)?
    } else if matches!(read.as_bytes(), [b'/' | b'\\', b'/' | b'\\', ..]) {
        scheme_relative_link(read)?
    } else if read.contains('\\') {
        // Escaping a backslash can turn what a client reads as the host into user info.
        return None;
    } else {
        // The cap comes first: the walk through `feed:` wrappers is quadratic in the length.
        Some(escape_link(read))
            .filter(|printed| printed.len() <= MAX_LINK_BYTES && names_no_refused_host(printed))?
    };
    (!printed.is_empty() && printed.len() <= MAX_LINK_BYTES).then_some(printed)
}

/// Whether the scheme of `link` is `http` or `https`.
fn is_web(link: &str) -> bool {
    link.split_once(':').is_some_and(|(scheme, _)| {
        scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
    })
}

/// A `//host` link, accepted in both readings. It takes the `http` spelling when that one
/// keeps an explicit port, which the `https` spelling drops for 443.
fn scheme_relative_link(link: &str) -> Option<String> {
    let http = web_link(&format!("http:{link}"))?;
    let https = web_link(&format!("https:{link}"))?;
    let printed = if validate_url(&http).ok()?.port().is_some() {
        http.strip_prefix("http:")
    } else {
        https.strip_prefix("https:")
    };
    printed.map(String::from)
}

/// Schemes whose links name no host, unless a client takes the scheme for a user name.
const HOSTLESS_SCHEMES: [&str; 3] = ["mailto", "tel", "magnet"];

/// Whether a link that is neither `http(s)` nor scheme-relative, and every URL it wraps in
/// `feed:`, name no host that [`validate_url`] refuses.
fn names_no_refused_host(link: &str) -> bool {
    let alone = split_scheme(link).map_or_else(
        || accepts_reference(link),
        |(scheme, rest)| accepts_scheme(link, scheme, rest),
    );
    // Each step is shorter than the one before, and nesting costs no stack.
    alone && std::iter::successors(inside_feed(link), |link| inside_feed(link)).all(accepts_wrapped)
}

fn split_scheme(link: &str) -> Option<(&str, &str)> {
    link.split_once(':').filter(|(scheme, _)| {
        scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    })
}

/// The URL that a feed reader opens for a `feed:` link.
fn inside_feed(link: &str) -> Option<&str> {
    let (scheme, rest) = link.split_once(':')?;
    scheme
        .eq_ignore_ascii_case("feed")
        .then(|| rest.trim_start_matches('/'))
}

/// Whether the host of a link with a scheme is accepted, whatever the slashes before it.
fn accepts_scheme(link: &str, scheme: &str, rest: &str) -> bool {
    let after_slashes = rest.trim_start_matches('/');
    // Only inside `feed:`: `link` sends other web links elsewhere.
    if is_web(link) {
        return !is_globbed(after_slashes) && validate_url(link).is_ok();
    }
    let slashes = rest.len() - after_slashes.len();
    let is = |name: &&str| scheme.eq_ignore_ascii_case(name);
    // `file:path` and `file:///path` are local; with two or more than three slashes it names
    // a host. What `feed:` wraps is checked on its own.
    if (is(&"file") && matches!(slashes, 0 | 1 | 3))
        || (slashes < 2 && (is(&"feed") || HOSTLESS_SCHEMES.iter().any(is)))
    {
        return accepts_as_user(link);
    }
    // In `example.com:8080/x`, or with an empty port, what looks like a scheme is the host.
    let port = first_segment(rest);
    let scheme_is_host = slashes == 0
        && !port.starts_with('+')
        && (port.is_empty() || port.parse::<u16>().is_ok_and(|port| port != 0));
    accepts_authority(if scheme_is_host { link } else { after_slashes })
}

/// A feed reader takes what `feed:` wraps for a URL, or for a host without a scheme.
fn accepts_wrapped(link: &str) -> bool {
    split_scheme(link).map_or_else(
        || accepts_authority(link),
        |(scheme, rest)| accepts_scheme(link, scheme, rest),
    )
}

fn accepts_authority(authority: &str) -> bool {
    // ssh and git end the authority at `/` only, so an `@` after `#` or `?` moves their host.
    let to_slash = authority.split('/').next().unwrap_or_default();
    if is_globbed(to_slash)
        || to_slash
            .split_once(['#', '?'])
            .is_some_and(|(_, tail)| tail.contains('@'))
    {
        return false;
    }
    // Not the path: every level of nested `feed:` would parse it again.
    to_slash.is_empty()
        || to_slash.starts_with(['?', '#'])
        || validate_url(&format!("https://{to_slash}")).is_ok()
}

/// curl reads `mailto:a@host/path` as `host` with the user `mailto`. A bare `mailto:a@host` is
/// an ordinary address and is not read so.
fn accepts_as_user(link: &str) -> bool {
    let authority = first_segment(link);
    if is_globbed(authority) {
        return false;
    }
    let Some((_, host)) = authority.rsplit_once('@') else {
        return true;
    };
    (authority.len() == link.len() && !host.contains(':'))
        || !matches!(
            validate_url(&format!("https://{authority}")),
            Err(FetchError::BlockedAddress { .. })
        )
}

/// Whether a link without a scheme stays clear of refused hosts when a client, such as curl,
/// takes its first segment for one.
fn accepts_reference(link: &str) -> bool {
    let host = first_segment(link);
    // git reads `x?@host:path` as a user and a host.
    let moved_host = link
        .split('/')
        .next()
        .and_then(|to_slash| to_slash.split_once(['?', '#']))
        .and_then(|(_, tail)| tail.split_once('@'))
        .is_some_and(|(_, after)| after.contains(':'));
    if moved_host || is_globbed(host) {
        return false;
    }
    if matches!(host, "" | "." | "..") {
        return true;
    }
    match validate_url(&format!("https://{host}")) {
        Ok(_) => true,
        // ASSUMPTION: `2024/` or `0.9/` is a directory. It reads as an address in 0.0.0.0/8,
        // of which only 0.0.0.0 leads anywhere.
        Err(FetchError::BlockedAddress {
            reason: SsrfRejection::ReservedIp {
                ip: IpAddr::V4(ip), ..
            },
        }) => ip.octets()[0] == 0 && !ip.is_unspecified(),
        Err(FetchError::BlockedAddress { .. }) => false,
        // No relative path has a colon in its first segment, so this one is a broken host.
        Err(_) => !host.contains(':'),
    }
}

/// What a client may take for the host of a link without `//`.
fn first_segment(link: &str) -> &str {
    link.split(['/', '?', '#']).next().unwrap_or_default()
}

/// Whether curl would expand `{}` or `[]` before it reads the host that starts `authority`.
/// The brackets of an IPv6 address are not such a pattern.
fn is_globbed(authority: &str) -> bool {
    let segment = first_segment(authority);
    let ipv6 = segment.split_once('[').and_then(|(before, rest)| {
        let (address, after) = rest.split_once(']')?;
        address.parse::<Ipv6Addr>().ok().map(|_| [before, after])
    });
    ipv6.unwrap_or([segment, ""])
        .iter()
        .any(|part| part.contains(['{', '}', '[', ']']))
}

/// An http(s) link in the parser's own spelling, so that escaping it cannot move the host.
fn web_link(link: &str) -> Option<String> {
    let url = validate_url(link).ok()?;
    let printed = escape_link(url.as_str());
    let reread = validate_url(&printed).ok()?;
    let globbed = printed
        .split_once("//")
        .is_some_and(|(_, authority)| is_globbed(authority));
    (reread.host_str() == url.host_str() && !globbed).then_some(printed)
}

/// Percent-encodes what would end a quoted shell word or expand inside one, whitespace, and
/// the joiners and selectors that [`clean`] keeps for text.
fn escape_link(link: &str) -> String {
    let mut escaped = String::with_capacity(link.len());
    for c in link.chars() {
        let unsafe_in_link = c.is_whitespace()
            || matches!(
                c,
                '\'' | '"' | '`' | '$' | '\\' | '\u{200c}' | '\u{200d}' | '\u{fe0e}' | '\u{fe0f}'
            );
        if unsafe_in_link {
            for byte in c.encode_utf8(&mut [0; 4]).bytes() {
                // Writing to a `String` cannot fail.
                let _ = write!(escaped, "%{byte:02X}");
            }
        } else {
            escaped.push(c);
        }
    }
    escaped
}

/// A validator that the caller can quote on a shell command line, else nothing.
fn validator(value: Option<&str>, max: usize) -> Option<String> {
    value
        .filter(|value| {
            !value.is_empty()
                && value.len() <= max
                && value
                    .bytes()
                    .all(|byte| matches!(byte, b' '..=b'~') && !b"'`$\\".contains(&byte))
        })
        .map(String::from)
}

fn render(document: &impl Serialize) -> String {
    let mut line = serde_json::to_string(document).unwrap_or_else(|_| {
        // Unreachable for these types: they hold no map with non-string keys.
        r#"{"ok":false,"error":{"code":"parse","message":"cannot write the result"}}"#.to_string()
    });
    line.push('\n');
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::assert_matches;

    fn document(line: &str) -> Value {
        serde_json::from_str(line).unwrap()
    }

    fn feed_with(entries: usize, value: &str) -> ParsedFeed {
        let mut feed = ParsedFeed::new();
        for n in 0..entries {
            let mut entry = Entry::default();
            entry.id = Some(n.to_string().into());
            entry.title = Some(value.to_string());
            entry.link = Some(format!("https://example.com/{}", "a".repeat(2000)));
            feed.entries.push(entry);
        }
        feed
    }

    #[test]
    fn not_modified_is_a_success_without_entries() {
        let mut feed = ParsedFeed::new();
        feed.status = Some(304);
        feed.etag = Some("W/\"v1\"".to_string());

        let doc = document(&fetch(&feed, 10).unwrap());

        assert_eq!(doc["not_modified"], true);
        assert_eq!(doc["total_entries"], Value::Null);
        assert_eq!(doc["entries"], json!([]));
        assert_eq!(doc["etag"], "W/\"v1\"");
    }

    #[test]
    fn a_broken_document_with_nothing_in_it_fails() {
        let mut feed = ParsedFeed::new();
        assert!(fetch(&feed, 10).is_ok());
        feed.bozo = true;
        assert_matches!(fetch(&feed, 10), Err(CliError::NothingExtractable(None)));
        feed.feed.title = Some("t".to_string());
        assert!(fetch(&feed, 10).is_ok());
    }

    #[test]
    fn entries_are_dropped_until_the_document_fits() {
        let feed = feed_with(100, &"\"".repeat(1000));

        let line = fetch(&feed, 100).unwrap();

        assert!(line.len() <= MAX_DOCUMENT_BYTES, "{}", line.len());
        let doc = document(&line);
        assert_eq!(doc["truncated"], true);
        assert_eq!(doc["total_entries"], 100);
        let kept = doc["entries"].as_array().unwrap();
        assert!(!kept.is_empty() && kept.len() < 100);
        assert_eq!(kept[0]["title"].as_str().unwrap().chars().count(), 300);
    }

    #[test]
    fn text_is_shortened_until_the_document_fits() {
        let mut feed = feed_with(1, "t");
        feed.entries[0].content = vec![feedparser_rs::Content::plain("\n\"".repeat(40_000))];
        let id = entry_ids(&feed.entries)[0].to_string();

        let line = show(&feed, &id, 80_000).unwrap();

        assert!(line.len() <= MAX_DOCUMENT_BYTES, "{}", line.len());
        assert_eq!(document(&line)["truncated"], true);
    }

    #[test]
    fn text_is_cut_at_max_chars() {
        let mut feed = feed_with(1, "t");
        feed.entries[0].content = vec![feedparser_rs::Content::plain("éééé")];
        let id = entry_ids(&feed.entries)[0].to_string();

        let doc = document(&show(&feed, &id, 2).unwrap());

        assert_eq!(doc["text"], "éé");
        assert_eq!(doc["total_chars"], 4);
        assert_eq!(doc["truncated"], true);
    }

    #[test]
    fn a_validator_that_cannot_be_quoted_is_dropped() {
        for unsafe_value in ["a'b", "a`b", "a$b", "a\\b", "a\nb", "é", ""] {
            assert_eq!(validator(Some(unsafe_value), 64), None, "{unsafe_value:?}");
        }
        assert_eq!(
            validator(Some("W/\"x y\""), 64).as_deref(),
            Some("W/\"x y\"")
        );
        assert_eq!(validator(Some("abc"), 2), None);
    }

    #[test]
    fn a_link_over_the_cap_is_dropped() {
        assert_eq!(link(Some(&"a".repeat(MAX_LINK_BYTES + 1))), None);
        assert_eq!(
            link(Some("https://e.com/\u{1}x")).as_deref(),
            Some("https://e.com/x")
        );
    }

    #[test]
    fn a_link_never_points_at_a_refused_host() {
        for refused in [
            "http://127.0.0.1\u{200e}/x",
            "http:127.0.0.1/x",
            "ht\ttp://127.0.0.1/",
            "//127.0.0.1/x",
            "\\\\localhost\\x",
            "/\t/[::1]/x",
            "a\\@127.0.0.1",
        ] {
            assert_eq!(link(Some(refused)), None, "{refused:?}");
        }
    }

    #[test]
    fn the_host_of_a_link_of_any_scheme_is_checked() {
        for refused in [
            "FTP:///127.0.0.1/x",
            "ssh://user@10.0.0.1:22/x",
            "git+ssh://[::1]/x",
            "ssh://exa mple.com/x",
            "ssh://user@/x",
            "Feed:///HTTP://127.0.0.1/x",
            "feed:http:127.0.0.1/x",
            "ssh://good.example#@127.0.0.1/",
            "ssh://good.example?@127.0.0.1/",
            "git://#@10.0.0.1/repo",
            "ftp:good.example?x@127.0.0.1",
            "feed:ftp://127.0.0.1/x",
            "feed:feed://127.0.0.1/x",
            "feed:ssh://127.0.0.1/x",
            "feed://Feed:FTP:127.0.0.1/x",
            "feed:ssh://good.example#@127.0.0.1/",
            "feed://localhost:80/x",
        ] {
            assert_eq!(link(Some(refused)), None, "{refused:?}");
        }
        for kept in [
            "file:///etc/hosts",
            "file://",
            "ftp:",
            "urn:uuid:1",
            "path?u=ssh://127.0.0.1/",
            "a/b://127.0.0.1",
            "ssh://example.com/a#@b",
            "ssh://example.com?a=1",
            "feed://example.com:8080/x",
            "feed:ftp://example.com/x",
            "feed:feed://example.com/x",
            "feed://ssh://example.com/x",
        ] {
            assert_eq!(link(Some(kept)).as_deref(), Some(kept), "{kept:?}");
        }
    }

    #[test]
    fn a_host_is_checked_whatever_the_slashes_after_the_scheme() {
        for refused in [
            "feed:127.0.0.1/x",
            "feed:/127.0.0.1/x",
            "feed:////127.0.0.1/x",
            "feed:localhost/x",
            "feed:localhost:80/x",
            "FEED:%6c%6f%63%61%6c%68%6f%73%74/x",
            "feed:ssh:127.0.0.1/x",
            "feed:feed:2130706433/x",
            "sftp:/127.0.0.1/x",
            "sftp:127.0.0.1/x",
            "ssh:127.0.0.1/x",
            "git:/127.0.0.1/x",
            "smb:/127.0.0.1/x",
            "smb:////127.0.0.1/x",
            "ssh:///localhost/x",
            "file://127.0.0.1/share",
            "file:////127.0.0.1/share",
            "gopher:127.0.0.1/x",
            "news:a@127.0.0.1/x",
            "example.com:80@127.0.0.1/x",
            "localhost:8080/x",
            "ssh:0/x",
            "ssh:2130706433/x",
            "feed:printer.local:80/x",
            "localhost:?q=1",
            "localhost:#f",
            "printer.local:",
        ] {
            assert_eq!(link(Some(refused)), None, "{refused:?}");
        }
        for kept in [
            "mailto:a@example.com",
            "MAILTO:a@localhost",
            "tel:+15551234567",
            "urn:uuid:1",
            "tag:example.com,2026:1",
            "magnet:?xt=urn:btih:abc",
            "file:/etc/hosts",
            "file:///127.0.0.1/x",
            "feed:example.com/x",
            "feed:/example.com:8080/x",
            "news:comp.lang.rust",
            "sip:a@example.com",
            "callto:+15551234567",
            "callto:+1",
            "callto:+4412",
            "skype:echo123?call",
            "example.com:8080/x",
        ] {
            assert_eq!(link(Some(kept)).as_deref(), Some(kept), "{kept:?}");
        }
    }

    #[test]
    fn a_link_without_a_scheme_that_names_a_refused_host_is_dropped() {
        for refused in [
            "127.0.0.1/admin",
            "127.0.0.1",
            "localhost/x",
            "LocalHost./x",
            "printer.local?q=1",
            "user@127.0.0.1/x",
            "127.0.0.1:80/x",
            "localhost:8080/x",
            "[::1]/x",
            "[::1]:80",
            "::1/x",
            "127.1/x",
            "0x7f.0.0.1/x",
            "0177.0.0.1/x",
            "2130706433/x",
            "0/x",
            "10.0.0.1#f",
            "169.254.169.254/latest",
            "%31%32%37.0.0.1/x",
            "１２７.0.0.1/x",
        ] {
            assert_eq!(link(Some(refused)), None, "{refused:?}");
        }
        for kept in [
            "page.html",
            "a/b",
            "./a",
            "../a",
            "/localhost/x",
            "?q=127.0.0.1",
            "#localhost",
            "2024/01/post.html",
            "v1.2/notes",
            "example.com/x",
            "a@example.com",
            "page.html?at=12:30",
            "0.9/changes.html",
            "0.9.1/notes.html",
            "0.1/",
        ] {
            assert_eq!(link(Some(kept)).as_deref(), Some(kept), "{kept:?}");
        }
    }

    #[test]
    fn a_link_that_a_client_would_expand_before_its_host_is_dropped() {
        for refused in [
            "{127.0.0.1}:18080/admin",
            "{example.com,127.0.0.1}/admin",
            "example.com{/x,@127.0.0.1:18080/admin}",
            "ht{t}p://127.0.0.1/admin",
            "127.0.0.{1}/admin",
            "127.0.0.[1-1]/admin",
            "l{o}calhost/admin",
            "[a-b]@example.com/x",
            "http://{127.0.0.1}:18080/admin",
            "http://127.0.0.{1}/admin",
            "//{127.0.0.1}/admin",
            "ftp://{127.0.0.1}/admin",
            "news:127.0.0.{1}/admin",
            "mailto:a@{127.0.0.1}/admin",
            "feed:http://127.0.0.{1}/admin",
            "feed:{127.0.0.1}/admin",
        ] {
            assert_eq!(link(Some(refused)), None, "{refused:?}");
        }
        for kept in [
            "http://[2606:4700::1111]:8080/x",
            "//[2606:4700::1111]/x",
            "ssh://user@[2606:4700::1111]/x",
            "[2606:4700::1111]/x",
            "example.com/{id}[0]",
            "page?ids[]=1",
        ] {
            assert!(link(Some(kept)).is_some(), "{kept:?}");
        }
    }

    #[test]
    fn a_user_before_a_refused_host_is_seen_through_a_scheme() {
        for refused in [
            "mailto:a@127.0.0.1:18080/admin",
            "mailto:a@127.0.0.1/admin",
            "mailto:a@localhost:25",
            "tel:1@127.0.0.1/admin",
            "magnet:a@127.0.0.1/admin",
            "file:a@127.0.0.1/admin",
            "x?@127.0.0.1:repo",
            "x#@127.0.0.1:repo",
        ] {
            assert_eq!(link(Some(refused)), None, "{refused:?}");
        }
        for kept in [
            "mailto:a@localhost",
            "mailto:a@example.com?subject=x",
            "page?email=a@example.com",
        ] {
            assert_eq!(link(Some(kept)).as_deref(), Some(kept), "{kept:?}");
        }
    }

    #[test]
    fn the_host_is_found_under_any_depth_of_feed_wrappers() {
        let wrapped = |url: &str| format!("{}{url}", "feed://".repeat(250));
        assert_eq!(link(Some(&wrapped("ssh://127.0.0.1/x"))), None);
        let public = wrapped("ssh://example.com/x");
        assert_eq!(link(Some(&public)), Some(public.clone()));
    }

    #[test]
    fn a_link_over_the_cap_is_dropped_before_its_wrappers_are_walked() {
        // Walked first, this takes time quadratic in the length and the test does not finish.
        assert_eq!(link(Some(&"feed:".repeat(200_000))), None);
    }

    #[test]
    fn escaping_a_link_does_not_move_its_host() {
        for (value, printed) in [
            // A backslash ends the host, as a browser reads it; escaped it would be userinfo.
            (
                r"http://example.com\@127.0.0.1/admin",
                "http://example.com/@127.0.0.1/admin",
            ),
            (r"ftp://example.com\@127.0.0.1/admin", ""),
            ("//example.com:443", "//example.com:443/"),
            (
                r"http://example.com\@other.org/x",
                "http://example.com/@other.org/x",
            ),
            ("//cdn.example.com/$a", "//cdn.example.com/%24a"),
            ("relative/$a", "relative/%24a"),
        ] {
            let printed = Some(printed).filter(|printed| !printed.is_empty());
            assert_eq!(link(Some(value)).as_deref(), printed, "{value:?}");
        }
    }

    #[test]
    fn every_printed_link_is_checked() {
        let mut feed = feed_with(1, "t");
        let hostile = r"http://example.com\@127.0.0.1/";
        let safe = "http://example.com/@127.0.0.1/";
        feed.feed.link = Some(hostile.to_string());
        feed.href = Some("http://127.0.0.1\u{200e}/".to_string());
        feed.entries[0].link = Some(hostile.to_string());
        let id = entry_ids(&feed.entries)[0].to_string();

        let doc = document(&fetch(&feed, 1).unwrap());

        assert_eq!(doc["link"], safe);
        assert_eq!(doc["href"], Value::Null);
        assert_eq!(doc["entries"][0]["link"], safe);
        assert_eq!(document(&show(&feed, &id, 1).unwrap())["link"], safe);
    }

    #[test]
    fn a_link_cannot_leave_a_quoted_shell_word() {
        assert_eq!(
            link(Some("https://e.com/$(id)`id`';\"\\ a\u{200d}?q=1&r=é#f")).as_deref(),
            Some("https://e.com/%24(id)%60id%60%27;%22/%20a%E2%80%8D?q=1&r=%C3%A9#f")
        );
        // The cap applies to what is printed.
        assert_eq!(link(Some(&"'".repeat(MAX_LINK_BYTES / 2))), None);
    }

    #[test]
    fn a_failure_message_is_capped_and_status_is_optional() {
        let line = failure(&CliError::Usage("x".repeat(2000)));
        let doc = document(&line);

        assert_eq!(doc["error"]["code"], "usage");
        assert_eq!(
            doc["error"]["message"].as_str().unwrap().chars().count(),
            500
        );
        assert!(doc["error"].get("status").is_none());
    }
}
