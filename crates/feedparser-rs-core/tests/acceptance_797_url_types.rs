//! Acceptance test for #797: the 23 URL fields are typed `Option<Url>`. The check is the
//! compilation itself.

use feedparser_rs::{
    Content, Entry, FeedMeta, Generator, Image, MediaCopyright, Person, Source, TextConstruct,
    TextInput, Url,
};

#[expect(
    clippy::ref_option,
    reason = "asserts the exact field type Option<Url>"
)]
const fn url(_: &Option<Url>) {}

#[test]
fn url_fields_are_typed_as_url() {
    let _: fn(&FeedMeta) = |v| {
        url(&v.link);
        url(&v.icon);
        url(&v.logo);
        url(&v.docs);
        url(&v.license);
        url(&v.next_url);
    };
    let _: fn(&Entry) = |v| {
        url(&v.link);
        url(&v.comments);
        url(&v.license);
        url(&v.wfw_comment_rss);
        url(&v.external_url);
    };
    let _: fn(&Person, &TextInput, &Image) = |person, input, image| {
        url(&person.uri);
        url(&person.avatar);
        url(&input.link);
        url(&image.link);
    };
    let _: fn(&Content, &TextConstruct, &Generator) = |content, text, generator| {
        url(&content.base);
        url(&content.src);
        url(&text.base);
        url(&generator.href);
    };
    let _: fn(&Source, &MediaCopyright) = |source, copyright| {
        url(&source.href);
        url(&source.link);
        url(&source.base);
        url(&copyright.url);
    };
}
