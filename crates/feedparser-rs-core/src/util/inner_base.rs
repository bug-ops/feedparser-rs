//! Resolves the links of an XHTML value under the `xml:base` attributes inside it, which
//! ammonia removes without applying them (#788).
//!
//! Links under no inner base are left to ammonia, which joins them to the base of the value.

use super::base_url::BaseUrlContext;
use super::html_cost::UrlBudget;
use super::html_tags::{Splice, Tag, TagKind, Tags};
use super::sanitize::{VOID_ELEMENTS, contains_name_ci, resolve_embedded};
use std::borrow::Cow;
use std::collections::HashMap;

/// The elements still open and the bases they declare.
#[derive(Default)]
struct OpenElements<'a> {
    open: Vec<&'a str>,
    /// How many of `open` carry each name, so that a stray end tag costs nothing.
    names: HashMap<&'a str, usize>,
    /// Each declared base with the length of `open` up to its element.
    bases: Vec<(usize, BaseUrlContext)>,
}

impl<'a> OpenElements<'a> {
    fn base(&self) -> Option<&BaseUrlContext> {
        self.bases.last().map(|(_, base)| base)
    }

    fn open(&mut self, name: &'a str, base: Option<BaseUrlContext>) {
        self.open.push(name);
        *self.names.entry(name).or_default() += 1;
        if let Some(base) = base {
            self.bases.push((self.open.len(), base));
        }
    }

    /// Closes the innermost element called `name` and whatever is open inside it.
    fn close(&mut self, name: &str) {
        if self.names.get(name).is_none_or(|&count| count == 0) {
            return;
        }
        while let Some(closed) = self.open.pop() {
            if let Some(count) = self.names.get_mut(closed) {
                *count -= 1;
            }
            if closed == name {
                break;
            }
        }
        while self
            .bases
            .last()
            .is_some_and(|&(depth, _)| depth > self.open.len())
        {
            self.bases.pop();
        }
    }
}

/// The base `tag` declares, where `inherited` is in effect. An unsafe or oversized one leaves
/// `inherited` as it is.
fn declared_base(tag: &Tag<'_>, inherited: &BaseUrlContext) -> Option<BaseUrlContext> {
    let value = tag.attributes().find(|a| a.name == "xml:base")?.value?;
    Some(inherited.child_with_base(&html_escape::decode_html_entities(value.raw)))
}

/// Whether ammonia would resolve the attribute as a URL.
fn is_link(element: &str, attribute: &str) -> bool {
    attribute.eq_ignore_ascii_case("href")
        || attribute.eq_ignore_ascii_case("src")
        || (attribute.eq_ignore_ascii_case("cite")
            && contains_name_ci(&["blockquote", "q"], element.as_bytes()))
}

fn resolve_links(tag: &Tag<'_>, base: &BaseUrlContext, budget: &UrlBudget, out: &mut Splice<'_>) {
    for attribute in tag.attributes() {
        let Some(value) = attribute.value else {
            continue;
        };
        if !is_link(tag.name, attribute.name) {
            continue;
        }
        let url = html_escape::decode_html_entities(value.raw);
        if let Some(resolved) = resolve_embedded(base, budget, &url) {
            let escaped = html_escape::encode_double_quoted_attribute(&resolved);
            out.replace(value.span, &format!("\"{escaped}\""));
        }
    }
}

/// `markup` with the links under an inner `xml:base` resolved against it, `base` being the base
/// of the value. The URLs written are charged to `budget`.
pub(super) fn resolve<'a>(markup: &'a str, base: Option<&str>, budget: &UrlBudget) -> Cow<'a, str> {
    let outer = base.map_or_else(BaseUrlContext::new, BaseUrlContext::with_base);
    let mut elements = OpenElements::default();
    let mut out = Splice::new(markup);
    let mut tags = Tags::new(markup);
    while let Some(tag) = tags.next() {
        let TagKind::Start { self_closing } = tag.kind else {
            elements.close(tag.name);
            continue;
        };
        let own = declared_base(&tag, elements.base().unwrap_or(&outer));
        if let Some(base) = own.as_ref().or_else(|| elements.base()) {
            resolve_links(&tag, base, budget, &mut out);
        }
        if !self_closing && !contains_name_ci(VOID_ELEMENTS, tag.name.as_bytes()) {
            elements.open(tag.name, own);
        }
        tags.skip_raw_text(tag.name);
    }
    out.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolved(markup: &str, base: Option<&str>) -> String {
        resolve(markup, base, &UrlBudget::new(&markup.repeat(4))).into_owned()
    }

    #[test]
    fn only_links_under_an_inner_base_are_rewritten() {
        let markup = "<a href=p></a><q xml:base=\"http://in.org/\" cite='c'><a href = \"p\">x</a>\
                      </q><a href=\"p\">y</a><p cite=\"c\"></p>";
        assert_eq!(
            resolved(markup, Some("http://out.org/")),
            "<a href=p></a><q xml:base=\"http://in.org/\" cite=\"http://in.org/c\">\
             <a href = \"http://in.org/p\">x</a></q><a href=\"p\">y</a><p cite=\"c\"></p>"
        );
    }

    #[test]
    fn stray_and_same_named_end_tags_do_not_close_a_base() {
        let markup = "<div xml:base=\"http://in.org/\"><div></div></p><a href=\"p\"></a></div>\
                      <a href=\"q\"></a>";
        let out = resolved(markup, None);
        assert!(out.contains("href=\"http://in.org/p\""), "{out}");
        assert!(out.contains("href=\"q\""), "{out}");
    }

    #[test]
    fn a_base_nothing_can_be_joined_to_leaves_the_links_as_written() {
        for base in ["sub/", "ftp://in.org/", "http://localhost/", ""] {
            let markup = format!("<p xml:base=\"{base}\"><a href=\"p\">x</a></p>");
            assert!(matches!(
                resolve(&markup, None, &UrlBudget::new(&markup)),
                Cow::Borrowed(_)
            ));
        }
    }

    #[test]
    fn urls_past_the_budget_are_left_as_written() {
        let markup = format!(
            "<p xml:base=\"http://in.org/{}/\">{}</p>",
            "a".repeat(400),
            "<a href=p></a>".repeat(10_000)
        );
        let out = resolve(&markup, None, &UrlBudget::new(&markup));
        // The URLs, and the quotes put around each.
        assert!(out.len() <= 18 * markup.len(), "{}", out.len());
        assert!(out.ends_with("<a href=p></a></p>"));
    }
}
