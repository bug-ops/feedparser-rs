//! Closed sets of the field names accepted by `Entry` and `FeedMeta` dict-style access.
//!
//! One list per type is the single source for name parsing, `keys()` order and alias targets.

macro_rules! field_keys {
    (
        $(#[$meta:meta])*
        $name:ident {
            listed { $($variant:ident => $key:literal $(| $alt:literal)?),+ $(,)? }
            unlisted { $($hidden:ident => $hidden_key:literal),* $(,)? }
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name {
            $($variant,)+
            $($hidden,)*
        }

        impl $name {
            /// Variants reported by `keys()`, in reporting order.
            pub const LISTED: &[Self] = &[$(Self::$variant),+];

            #[cfg(test)]
            const ALL: &[Self] = &[$(Self::$variant,)+ $(Self::$hidden),*];

            /// Canonical Python name of the field.
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $key,)+
                    $(Self::$hidden => $hidden_key,)*
                }
            }

            /// Parses a canonical or alternative name; deprecated aliases are not included.
            pub fn from_key(key: &str) -> Option<Self> {
                match key {
                    $($key $(| $alt)? => Some(Self::$variant),)+
                    $($hidden_key => Some(Self::$hidden),)*
                    _ => None,
                }
            }
        }
    };
}

field_keys! {
    /// Field of a parse result; `channel` and `items` are the deprecated container names.
    ParsedFeedKey {
        listed {
            Feed => "feed" | "channel",
            Entries => "entries" | "items",
            Bozo => "bozo",
            BozoException => "bozo_exception",
            Encoding => "encoding",
            Version => "version",
            Namespaces => "namespaces",
            Status => "status",
            Href => "href",
            Etag => "etag",
            Modified => "modified",
            Headers => "headers",
        }
        unlisted {}
    }
}

field_keys! {
    /// Field of an `Entry`.
    EntryKey {
        listed {
            Id => "id",
            Title => "title",
            TitleDetail => "title_detail",
            Subtitle => "subtitle",
            SubtitleDetail => "subtitle_detail",
            Link => "link",
            Links => "links",
            Summary => "summary",
            SummaryDetail => "summary_detail",
            Content => "content",
            Published => "published",
            PublishedParsed => "published_parsed",
            Updated => "updated",
            UpdatedParsed => "updated_parsed",
            Created => "created",
            CreatedParsed => "created_parsed",
            Expired => "expired",
            ExpiredParsed => "expired_parsed",
            Author => "author",
            AuthorDetail => "author_detail",
            Authors => "authors",
            Contributors => "contributors",
            Publisher => "publisher",
            PublisherDetail => "publisher_detail",
            Tags => "tags",
            Enclosures => "enclosures",
            Comments => "comments",
            Source => "source",
            Itunes => "itunes",
            Image => "image",
            PodcastTranscripts => "podcast_transcripts",
            PodcastPersons => "podcast_persons",
            License => "license",
            Where => "where" | "where_",
            DcCreator => "dc_creator",
            DcDate => "dc_date",
            DcDateParsed => "dc_date_parsed",
            SlashComments => "slash_comments",
            SlashHitParade => "slash_hit_parade",
            WfwCommentRss => "wfw_commentrss",
            Rights => "rights",
            RightsDetail => "rights_detail",
            DcRights => "dc_rights",
            DcSubject => "dc_subject",
            MediaThumbnail => "media_thumbnail",
            MediaContent => "media_content",
            MediaCredit => "media_credit",
            MediaCopyright => "media_copyright",
            MediaRating => "media_rating",
            MediaKeywords => "media_keywords",
            MediaDescription => "media_description",
            MediaTitle => "media_title",
            Podcast => "podcast",
            ThrInReplyTo => "thr_in_reply_to",
            ThrTotal => "thr_total",
            GuidIsLink => "guidislink",
            JsonExtensions => "json_extensions",
        }
        unlisted {
            ItunesAuthor => "itunes_author",
            ItunesDuration => "itunes_duration",
            ItunesEpisode => "itunes_episode",
            ItunesSeason => "itunes_season",
            ItunesExplicit => "itunes_explicit",
            ItunesEpisodeType => "itunes_episodetype",
            ItunesImage => "itunes_image",
            ItunesTitle => "itunes_title",
            GeoLat => "geo_lat",
            GeoLong => "geo_long",
            Copyright => "copyright",
            CopyrightDetail => "copyright_detail",
            ThrInReplyToFirst => "thr_in-reply-to",
            Language => "language",
            ExternalUrl => "external_url",
        }
    }
}

field_keys! {
    /// Field of a `FeedMeta`.
    FeedKey {
        listed {
            Title => "title",
            TitleDetail => "title_detail",
            Link => "link",
            Links => "links",
            Subtitle => "subtitle",
            SubtitleDetail => "subtitle_detail",
            Summary => "summary",
            SummaryDetail => "summary_detail",
            Updated => "updated",
            UpdatedParsed => "updated_parsed",
            Published => "published",
            PublishedParsed => "published_parsed",
            Author => "author",
            AuthorDetail => "author_detail",
            Authors => "authors",
            Contributors => "contributors",
            Publisher => "publisher",
            PublisherDetail => "publisher_detail",
            Language => "language",
            Rights => "rights",
            RightsDetail => "rights_detail",
            Generator => "generator",
            GeneratorDetail => "generator_detail",
            Image => "image",
            Icon => "icon",
            Logo => "logo",
            Tags => "tags",
            Id => "id",
            Ttl => "ttl",
            Docs => "docs",
            Itunes => "itunes",
            Podcast => "podcast",
            License => "license",
            Syndication => "syndication",
            DcCreator => "dc_creator",
            DcPublisher => "dc_publisher",
            DcRights => "dc_rights",
            Where => "where" | "where_",
            NextUrl => "next_url",
            MediaThumbnail => "media_thumbnail",
            MediaContent => "media_content",
            MediaRating => "media_rating",
            MediaKeywords => "media_keywords",
            Cloud => "cloud",
            TextInput => "textinput",
            SkipHours => "skiphours",
            SkipDays => "skipdays",
            JsonExtensions => "json_extensions",
        }
        unlisted {
            ItunesAuthor => "itunes_author",
            ItunesExplicit => "itunes_explicit",
            ItunesImage => "itunes_image",
            ItunesBlock => "itunes_block",
            ItunesComplete => "itunes_complete",
            ItunesType => "itunes_type",
            ItunesNewFeedUrl => "itunes_new-feed-url",
            SyUpdatePeriod => "sy_updateperiod",
            SyUpdateFrequency => "sy_updatefrequency",
            SyUpdateBase => "sy_updatebase",
            GeoLat => "geo_lat",
            GeoLong => "geo_long",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_every_name_round_trips() {
        for &key in EntryKey::ALL {
            assert_eq!(EntryKey::from_key(key.as_str()), Some(key));
        }
        for &key in ParsedFeedKey::ALL {
            assert_eq!(ParsedFeedKey::from_key(key.as_str()), Some(key));
        }
        assert_eq!(
            ParsedFeedKey::from_key("channel"),
            Some(ParsedFeedKey::Feed)
        );
        assert_eq!(
            ParsedFeedKey::from_key("items"),
            Some(ParsedFeedKey::Entries)
        );
        for &key in FeedKey::ALL {
            assert_eq!(FeedKey::from_key(key.as_str()), Some(key));
        }
    }

    #[test]
    fn test_alternative_and_unknown_names() {
        assert_eq!(EntryKey::from_key("where_"), Some(EntryKey::Where));
        assert_eq!(FeedKey::from_key("where_"), Some(FeedKey::Where));
        assert_eq!(EntryKey::from_key("guid"), None);
        assert_eq!(FeedKey::from_key("url"), None);
    }
}
