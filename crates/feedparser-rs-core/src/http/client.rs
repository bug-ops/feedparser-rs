use super::error::{FetchError, HeaderField, TransportError};
use super::resolver::SsrfSafeResolver;
use super::response::FeedHttpResponse;
use super::validation::validate_url;
use crate::error::Result;
use crate::limits::ParserLimits;
use reqwest::blocking::{Client, Response};
use reqwest::header::{
    ACCEPT, ACCEPT_ENCODING, HeaderMap, HeaderName, HeaderValue, IF_MODIFIED_SINCE, IF_NONE_MATCH,
    USER_AGENT,
};
use std::collections::HashMap;
use std::io::Read;
use std::sync::Arc;
use std::time::Duration;

/// Maximum number of redirects to follow before aborting, matching the hop
/// count `reqwest::redirect::Policy::limited` used to enforce. A custom
/// policy does not get this for free, so [`FeedHttpClient::redirect_policy`]
/// enforces it explicitly alongside SSRF re-validation.
const MAX_REDIRECTS: usize = 10;

/// Default per-request timeout used both to build the underlying
/// `reqwest::blocking::Client` in [`FeedHttpClient::new`] and to seed
/// [`FeedHttpClient::timeout`], so the two never drift apart.
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// HTTP client for fetching feeds
pub struct FeedHttpClient {
    client: Client,
    user_agent: String,
    timeout: Duration,
    max_body_size: usize,
}

impl FeedHttpClient {
    /// Creates a new HTTP client with default settings
    ///
    /// Default settings:
    /// - 30 second timeout
    /// - Gzip, deflate, and brotli compression enabled
    /// - Maximum 10 redirects, each re-validated against the SSRF checks
    /// - DNS resolution re-validated against the SSRF checks to close
    ///   DNS-rebinding gaps between validation and connect time
    /// - No system/environment proxy (`HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY`)
    ///   is honored: a proxy connects through a hostname that is resolved by
    ///   the proxy itself, not by the DNS-rebinding-safe resolver above,
    ///   which would silently defeat that protection
    /// - Custom User-Agent
    /// - Response bodies capped at [`ParserLimits::max_feed_size_bytes`]'s default
    ///   (see [`Self::with_max_body_size`])
    ///
    /// # Errors
    ///
    /// Returns `FeedError::Fetch` if the underlying HTTP client cannot be created.
    pub fn new() -> Result<Self> {
        let client = Client::builder()
            .timeout(DEFAULT_TIMEOUT)
            .gzip(true)
            .deflate(true)
            .brotli(true)
            .redirect(Self::redirect_policy())
            .dns_resolver(Arc::new(SsrfSafeResolver))
            .no_proxy()
            .build()
            .map_err(|e| FetchError::Transport(TransportError::new(e)))?;

        Ok(Self {
            client,
            user_agent: format!(
                "feedparser-rs/{} (+https://github.com/bug-ops/feedparser-rs)",
                env!("CARGO_PKG_VERSION")
            ),
            timeout: DEFAULT_TIMEOUT,
            max_body_size: ParserLimits::default().max_feed_size_bytes,
        })
    }

    /// Decides whether a redirect hop should be followed.
    ///
    /// Extracted from [`Self::redirect_policy`] so the decision can be unit
    /// tested directly: `reqwest::redirect::Attempt` has no public
    /// constructor, so the policy closure itself cannot be exercised without
    /// a live HTTP round trip.
    ///
    /// # Errors
    ///
    /// Returns [`FetchError::TooManyRedirects`] if the hop count exceeds
    /// `MAX_REDIRECTS`, or the SSRF rejection if `next_url` fails validation.
    fn should_follow_redirect(
        next_url: &str,
        previous_hops: usize,
    ) -> std::result::Result<(), FetchError> {
        if previous_hops > MAX_REDIRECTS {
            return Err(FetchError::TooManyRedirects);
        }

        validate_url(next_url)?;
        Ok(())
    }

    /// Builds a redirect policy that re-validates every hop against the SSRF
    /// checks in [`validate_url`], not just the initial request URL.
    ///
    /// `reqwest`'s built-in `Policy::limited` only counts hops — it never
    /// re-runs SSRF validation on the `Location` header, so a malicious
    /// server could pass the initial check and then redirect to an internal
    /// address (e.g. cloud metadata endpoints) and have it followed
    /// silently. A custom policy also does not enforce a hop limit on its
    /// own, so [`Self::should_follow_redirect`] replicates `Policy::limited`'s
    /// bound explicitly.
    fn redirect_policy() -> reqwest::redirect::Policy {
        reqwest::redirect::Policy::custom(|attempt| {
            match Self::should_follow_redirect(attempt.url().as_str(), attempt.previous().len()) {
                Ok(()) => attempt.follow(),
                Err(e) => attempt.error(e),
            }
        })
    }

    /// Sets a custom User-Agent header
    ///
    /// # Security
    ///
    /// User-Agent is truncated to 512 bytes to prevent header injection attacks.
    #[must_use]
    pub fn with_user_agent(mut self, mut agent: String) -> Self {
        // Truncate to 512 bytes to prevent header injection
        const MAX_USER_AGENT_LEN: usize = 512;
        agent.truncate(agent.floor_char_boundary(MAX_USER_AGENT_LEN));
        self.user_agent = agent;
        self
    }

    /// Sets the per-request timeout applied to every [`Self::get`] call.
    ///
    /// The value is a total deadline covering connection, all redirect hops,
    /// and the full response body — not a per-hop timeout. `Duration::ZERO`
    /// means "time out immediately", not "disable the timeout"; this API has
    /// no way to disable it entirely. Values above one hour are clamped to
    /// one hour: `reqwest`'s blocking wait computes its deadline as
    /// `Instant::now() + timeout` without an overflow check, so passing
    /// `Duration::MAX` (or another value near the `Instant` range limit)
    /// would otherwise panic instead of erroring.
    #[must_use]
    pub const fn with_timeout(mut self, timeout: Duration) -> Self {
        const MAX_TIMEOUT_SECS: u64 = 3600;
        self.timeout = if timeout.as_secs() > MAX_TIMEOUT_SECS {
            Duration::from_secs(MAX_TIMEOUT_SECS)
        } else {
            timeout
        };
        self
    }

    /// Caps the size of the response body read by [`Self::get`].
    ///
    /// The limit applies to the decompressed bytes, so a small compressed response
    /// cannot expand without bound. At most `max_bytes + 1` bytes are read; a longer
    /// body makes [`Self::get`] return [`FetchError::BodyTooLarge`], except for a 4xx or 5xx
    /// response, whose body is truncated to the limit so that the status survives.
    /// `usize::MAX` removes the bound.
    ///
    /// # Examples
    ///
    /// ```
    /// use feedparser_rs::FeedHttpClient;
    ///
    /// let client = FeedHttpClient::new()?.with_max_body_size(1024 * 1024);
    /// # Ok::<(), feedparser_rs::FeedError>(())
    /// ```
    #[must_use]
    pub const fn with_max_body_size(mut self, max_bytes: usize) -> Self {
        self.max_body_size = max_bytes;
        self
    }

    #[cfg(test)]
    pub(crate) const fn max_body_size(&self) -> usize {
        self.max_body_size
    }

    /// Insert header with consistent error handling
    ///
    /// Helper method to reduce boilerplate in header insertion.
    #[inline]
    fn insert_header(
        headers: &mut HeaderMap,
        name: HeaderName,
        value: &str,
        field: HeaderField,
    ) -> std::result::Result<(), FetchError> {
        headers.insert(
            name,
            HeaderValue::from_str(value).map_err(|_| FetchError::InvalidHeader { name: field })?,
        );
        Ok(())
    }

    /// Fetches a feed from the given URL
    ///
    /// Supports conditional GET with `ETag` and `Last-Modified` headers.
    ///
    /// # Arguments
    ///
    /// * `url` - HTTP/HTTPS URL to fetch
    /// * `etag` - Optional `ETag` from previous fetch
    /// * `modified` - Optional `Last-Modified` from previous fetch
    /// * `extra_headers` - Additional custom headers
    ///
    /// # Errors
    ///
    /// Returns `FeedError::Fetch` with [`FetchError::InvalidUrl`] or
    /// [`FetchError::BlockedAddress`] for a rejected URL or redirect hop,
    /// [`FetchError::TooManyRedirects`], [`FetchError::InvalidHeader`],
    /// [`FetchError::BodyTooLarge`] for the body of a response below status 400
    /// that exceeds the limit set by [`Self::with_max_body_size`], and
    /// [`FetchError::Transport`] for any other failure. A 4xx or 5xx status is not
    /// an error here: the response is returned with its status.
    pub fn get(
        &self,
        url: &str,
        etag: Option<&str>,
        modified: Option<&str>,
        extra_headers: Option<&HeaderMap>,
    ) -> Result<FeedHttpResponse> {
        // Validate URL to prevent SSRF attacks
        let validated_url = validate_url(url)?;
        let url_str = validated_url.as_str();

        let mut headers = HeaderMap::new();

        // Standard headers
        Self::insert_header(
            &mut headers,
            USER_AGENT,
            &self.user_agent,
            HeaderField::UserAgent,
        )?;

        headers.insert(
            ACCEPT,
            HeaderValue::from_static(
                "application/rss+xml, application/atom+xml, application/xml, text/xml, */*",
            ),
        );

        headers.insert(
            ACCEPT_ENCODING,
            HeaderValue::from_static("gzip, deflate, br"),
        );

        // Conditional GET headers with length validation
        if let Some(etag_val) = etag {
            // Truncate ETag to 1KB to prevent oversized headers
            const MAX_ETAG_LEN: usize = 1024;
            let sanitized_etag = truncate_at_char_boundary(etag_val, MAX_ETAG_LEN);
            Self::insert_header(
                &mut headers,
                IF_NONE_MATCH,
                sanitized_etag,
                HeaderField::IfNoneMatch,
            )?;
        }

        if let Some(modified_val) = modified {
            // Truncate Last-Modified to 64 bytes (RFC 822 dates are ~30 bytes)
            const MAX_MODIFIED_LEN: usize = 64;
            let sanitized_modified = truncate_at_char_boundary(modified_val, MAX_MODIFIED_LEN);
            Self::insert_header(
                &mut headers,
                IF_MODIFIED_SINCE,
                sanitized_modified,
                HeaderField::IfModifiedSince,
            )?;
        }

        // Merge extra headers
        if let Some(extra) = extra_headers {
            headers.extend(extra.clone());
        }

        let request = self.build_request(url_str, headers)?;

        let response = self
            .client
            .execute(request)
            .map_err(FetchError::from_request_error)?;

        self.build_response(response)
    }

    /// Builds the GET request for `url_str` with `headers`, applying the
    /// configured per-request timeout.
    ///
    /// Extracted from [`Self::get`] so the built [`reqwest::blocking::Request`]
    /// can be inspected directly in tests (via [`reqwest::blocking::Request::timeout`])
    /// without a network round trip.
    ///
    /// # Errors
    ///
    /// Returns [`FetchError::Transport`] if the request cannot be constructed.
    fn build_request(
        &self,
        url_str: &str,
        headers: HeaderMap,
    ) -> std::result::Result<reqwest::blocking::Request, FetchError> {
        self.client
            .get(url_str)
            .headers(headers)
            .timeout(self.timeout)
            .build()
            .map_err(FetchError::from_request_error)
    }

    /// Converts `reqwest` Response to `FeedHttpResponse`
    fn build_response(&self, response: Response) -> Result<FeedHttpResponse> {
        let status = response.status().as_u16();
        let url = response.url().to_string();

        // Convert headers to HashMap with pre-allocated capacity
        let mut headers_map = HashMap::with_capacity(response.headers().len());
        for (name, value) in response.headers() {
            if let Ok(val_str) = value.to_str() {
                headers_map.insert(name.to_string(), val_str.to_string());
            }
        }

        // Extract caching headers
        let etag = headers_map.get("etag").cloned();
        let last_modified = headers_map.get("last-modified").cloned();
        let content_type = headers_map.get("content-type").cloned();

        // Read body (handles gzip/deflate automatically)
        let body = if status == 304 {
            // Not Modified - no body
            Vec::new()
        } else {
            self.read_body(status, response)?
        };

        Ok(FeedHttpResponse {
            status,
            url,
            headers: headers_map,
            body,
            etag,
            last_modified,
            content_type,
        })
    }

    /// Reads `body` up to one byte past the limit, enough to tell that it is too long.
    fn read_body(&self, status: u16, body: impl Read) -> Result<Vec<u8>> {
        let max = self.max_body_size;
        let read_limit = u64::try_from(max).unwrap_or(u64::MAX).saturating_add(1);

        let mut bytes = Vec::new();
        body.take(read_limit)
            .read_to_end(&mut bytes)
            .map_err(|e| FetchError::Transport(TransportError::new(e)))?;

        if status >= 400 {
            bytes.truncate(max);
        } else if bytes.len() > max {
            return Err(FetchError::BodyTooLarge { limit: max }.into());
        }
        Ok(bytes)
    }
}

/// Longest prefix of `s` that is at most `max` bytes and ends on a char boundary.
fn truncate_at_char_boundary(s: &str, max: usize) -> &str {
    s.get(..s.floor_char_boundary(max)).unwrap_or(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::GzEncoder};
    use std::assert_matches;
    use std::io::Write as _;

    #[test]
    fn test_truncate_at_char_boundary() {
        assert_eq!(truncate_at_char_boundary("abc", 4), "abc");
        assert_eq!(truncate_at_char_boundary("abc", 3), "abc");
        assert_eq!(truncate_at_char_boundary("abcd", 3), "abc");
        assert_eq!(truncate_at_char_boundary("aéé", 4), "aé");
        assert_eq!(truncate_at_char_boundary("é", 1), "");
    }

    /// Serves `body` from a local server and reads it through `client`, bypassing
    /// `get` whose SSRF checks reject loopback addresses.
    #[expect(
        clippy::significant_drop_tightening,
        reason = "the mockito server must outlive the request under test"
    )]
    fn fetch_local(
        client: &FeedHttpClient,
        body: &[u8],
        content_encoding: Option<&str>,
    ) -> Result<FeedHttpResponse> {
        let mut server = mockito::Server::new();
        let mut mock = server.mock("GET", "/feed").with_body(body);
        if let Some(encoding) = content_encoding {
            mock = mock.with_header("content-encoding", encoding);
        }
        let _mock = mock.create();

        let response = client
            .client
            .get(format!("{}/feed", server.url()))
            .send()
            .unwrap();
        client.build_response(response)
    }

    fn assert_too_large(result: Result<FeedHttpResponse>, max: usize) {
        let message = result.map(|response| response.body.len()).unwrap_err();
        assert!(
            message
                .to_string()
                .contains(&format!("Response body exceeds the limit of {max} bytes")),
            "{message}"
        );
    }

    #[test]
    fn test_body_limit_applies_to_decompressed_bytes() {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
        encoder.write_all(&vec![b'a'; 1024 * 1024]).unwrap();
        let bomb = encoder.finish().unwrap();
        assert!(bomb.len() < 4096);

        let client = FeedHttpClient::new().unwrap().with_max_body_size(4096);
        assert_too_large(fetch_local(&client, &bomb, Some("gzip")), 4096);
    }

    #[test]
    fn test_body_limit_boundaries() {
        let client = |max| FeedHttpClient::new().unwrap().with_max_body_size(max);

        let exact = fetch_local(&client(4), b"abcd", None).unwrap();
        assert_eq!(exact.body, b"abcd");
        assert_too_large(fetch_local(&client(3), b"abcd", None), 3);
        assert_too_large(fetch_local(&client(0), b"a", None), 0);
        assert!(fetch_local(&client(0), b"", None).is_ok());

        let unbounded = fetch_local(&client(usize::MAX), b"abcd", None).unwrap();
        assert_eq!(unbounded.body, b"abcd");
    }

    #[test]
    fn test_body_limit_default_matches_parser_limits() {
        let client = FeedHttpClient::new().unwrap();
        assert_eq!(
            client.max_body_size(),
            ParserLimits::default().max_feed_size_bytes
        );
    }

    #[test]
    fn test_client_creation() {
        let client = FeedHttpClient::new();
        assert!(client.is_ok());
    }

    // === Redirect re-validation tests ===

    #[test]
    fn test_redirect_rejects_metadata_endpoint() {
        let result =
            FeedHttpClient::should_follow_redirect("http://169.254.169.254/latest/meta-data/", 1);
        assert!(result.is_err());
    }

    #[test]
    fn test_redirect_rejects_private_ip() {
        let result = FeedHttpClient::should_follow_redirect("http://10.0.0.5/admin", 1);
        assert!(result.is_err());
    }

    #[test]
    fn test_redirect_allows_public_ip_within_hop_limit() {
        let result = FeedHttpClient::should_follow_redirect("http://8.8.8.8/", 1);
        assert!(result.is_ok());
    }

    #[test]
    fn test_redirect_rejects_over_hop_limit_even_for_safe_url() {
        let result = FeedHttpClient::should_follow_redirect("http://8.8.8.8/", MAX_REDIRECTS + 1);
        assert!(result.is_err());
    }

    #[test]
    fn test_redirect_allows_at_hop_limit() {
        let result = FeedHttpClient::should_follow_redirect("http://8.8.8.8/", MAX_REDIRECTS);
        assert!(result.is_ok());
    }

    #[expect(
        clippy::significant_drop_tightening,
        reason = "the mockito server must outlive the request under test"
    )]
    #[test]
    fn test_redirect_to_metadata_endpoint_rejected_end_to_end() {
        let mut server = mockito::Server::new();
        let mock = server
            .mock("GET", "/redirect")
            .with_status(302)
            .with_header("location", "http://169.254.169.254/latest/meta-data/")
            .create();

        // Bypasses the front-door `validate_url` (which would reject the
        // mockito server's loopback address) to exercise only the redirect
        // policy against a real HTTP redirect chain.
        let client = Client::builder()
            .redirect(FeedHttpClient::redirect_policy())
            .build()
            .unwrap();

        let url = format!("{}/redirect", server.url());
        let result = client.get(&url).send();

        let err = result.expect_err("redirect to a metadata IP must be rejected");
        // A broken policy would also error here (169.254.169.254 is
        // unroutable from the test host), so assert on the actual SSRF
        // rejection reason surviving through `describe_request_error`, not
        // just on any error — proving the *redirect policy itself* is what
        // rejected it, not a downstream connection failure.
        let description = crate::http::error_chain(&err);
        assert!(
            description.contains("Link-local address not allowed"),
            "expected the SSRF rejection reason in the error chain, got: {description}"
        );
        mock.assert();
    }

    #[expect(
        clippy::significant_drop_tightening,
        reason = "the mockito server must outlive the request under test"
    )]
    #[test]
    fn test_redirect_follows_legitimate_multi_hop_chain() {
        let mut server = mockito::Server::new();
        let addr = server.socket_address();

        let mock1 = server
            .mock("GET", "/hop1")
            .with_status(302)
            .with_header("location", "http://public.test/hop2")
            .create();
        let mock2 = server
            .mock("GET", "/hop2")
            .with_status(302)
            .with_header("location", "http://public.test/hop3")
            .create();
        let mock3 = server
            .mock("GET", "/hop3")
            .with_status(200)
            .with_body("ok")
            .create();

        // `.resolve()` points the SSRF-passing domain "public.test" at the
        // mock server's real (loopback) address, so the full policy +
        // resolver stack can be driven end-to-end offline without the
        // front door or `SsrfSafeResolver` rejecting the mock's actual
        // loopback IP — proving legitimate multi-hop chains still work.
        let client = Client::builder()
            .redirect(FeedHttpClient::redirect_policy())
            .dns_resolver(Arc::new(SsrfSafeResolver))
            .resolve("public.test", addr)
            .build()
            .unwrap();

        let url = format!("http://public.test:{}/hop1", addr.port());
        let response = client.get(&url).send().unwrap();

        assert_eq!(response.status().as_u16(), 200);
        mock1.assert();
        mock2.assert();
        mock3.assert();
    }

    #[expect(
        clippy::significant_drop_tightening,
        reason = "the mockito server must outlive the request under test"
    )]
    #[test]
    fn test_redirect_chain_rejects_metadata_after_legitimate_hops() {
        let mut server = mockito::Server::new();
        let addr = server.socket_address();

        let mock1 = server
            .mock("GET", "/hop1")
            .with_status(302)
            .with_header("location", "http://public.test/hop2")
            .create();
        let mock2 = server
            .mock("GET", "/hop2")
            .with_status(302)
            .with_header("location", "http://169.254.169.254/latest/meta-data/")
            .create();

        let client = Client::builder()
            .redirect(FeedHttpClient::redirect_policy())
            .dns_resolver(Arc::new(SsrfSafeResolver))
            .resolve("public.test", addr)
            .build()
            .unwrap();

        // This is issue #436's actual attack shape: an initial URL and its
        // first redirect both look legitimate, only the final hop targets
        // a cloud metadata address.
        let url = format!("http://public.test:{}/hop1", addr.port());
        let err = client.get(&url).send().expect_err(
            "a chain ending at a metadata IP must be rejected, even after legitimate hops",
        );

        let description = crate::http::error_chain(&err);
        assert!(
            description.contains("Link-local address not allowed"),
            "expected the SSRF rejection reason to survive a multi-hop chain, got: {description}"
        );
        mock1.assert();
        mock2.assert();
    }

    #[test]
    fn test_dns_resolver_wired_into_client_rejects_loopback() {
        let client = Client::builder()
            .dns_resolver(Arc::new(SsrfSafeResolver))
            .build()
            .unwrap();

        // Exercises the resolver as actually attached to a `Client` (not
        // just `SsrfSafeResolver::resolve` in isolation): "localhost"
        // resolves via the OS hosts file to 127.0.0.1/::1, both filtered
        // out, so the connection must fail before any bytes are sent.
        let result = client.get("http://localhost/").send();
        assert!(result.is_err());
    }

    #[test]
    fn test_custom_user_agent() {
        let client = FeedHttpClient::new()
            .unwrap()
            .with_user_agent("CustomBot/1.0".to_string());
        assert_eq!(client.user_agent, "CustomBot/1.0");
    }

    #[test]
    fn test_user_agent_truncated_to_512_bytes_at_char_boundary() {
        let client = FeedHttpClient::new()
            .unwrap()
            .with_user_agent("é".repeat(300));
        assert_eq!(client.user_agent, "é".repeat(256));

        let client = FeedHttpClient::new()
            .unwrap()
            .with_user_agent("a".repeat(511) + "é");
        assert_eq!(client.user_agent, "a".repeat(511));

        let exact = "b".repeat(512);
        let client = FeedHttpClient::new()
            .unwrap()
            .with_user_agent(exact.clone());
        assert_eq!(client.user_agent, exact);
    }

    #[test]
    fn test_custom_timeout() {
        let timeout = Duration::from_mins(1);
        let client = FeedHttpClient::new().unwrap().with_timeout(timeout);
        assert_eq!(client.timeout, timeout);
    }

    #[test]
    fn test_with_timeout_clamps_absurd_duration() {
        // `Duration::MAX` would overflow `Instant::now() + timeout` inside
        // reqwest's blocking wait and panic; it must be clamped instead.
        let client = FeedHttpClient::new().unwrap().with_timeout(Duration::MAX);
        assert_eq!(client.timeout, Duration::from_hours(1));
    }

    #[test]
    fn test_build_request_applies_configured_timeout() {
        // Deterministic, network-free complement to the end-to-end tests
        // below: asserts the timeout is actually wired onto the built
        // request, not just stored on the struct.
        let timeout = Duration::from_secs(7);
        let client = FeedHttpClient::new().unwrap().with_timeout(timeout);
        let request = client
            .build_request("https://example.test/feed.xml", HeaderMap::new())
            .unwrap();
        assert_eq!(request.timeout(), Some(&timeout));
    }

    /// A client that reaches the local server at `addr` as `public.test`, so `get`
    /// runs end to end, including `validate_url`, which rejects loopback addresses.
    fn local_client(addr: std::net::SocketAddr, timeout: Duration) -> FeedHttpClient {
        let client = Client::builder()
            .dns_resolver(Arc::new(SsrfSafeResolver))
            .resolve("public.test", addr)
            .build()
            .unwrap();

        FeedHttpClient {
            client,
            user_agent: "test-agent".to_string(),
            timeout,
            max_body_size: usize::MAX,
        }
    }

    #[expect(
        clippy::significant_drop_tightening,
        reason = "the mockito server must outlive the request under test"
    )]
    #[test]
    fn test_url_parsing_bounds_download_by_feed_size_limit() {
        let mut server = mockito::Server::new();
        let addr = server.socket_address();
        let mock = server
            .mock("GET", "/big")
            .with_body("a".repeat(100))
            .create();
        let options = crate::ParseOptions {
            limits: ParserLimits {
                max_feed_size_bytes: 10,
                ..ParserLimits::default()
            },
            ..crate::ParseOptions::default()
        };

        // The client starts unbounded, so only the options can cap the download.
        let client = local_client(addr, Duration::from_secs(5));
        let url = format!("http://public.test:{}/big", addr.port());
        let message = crate::fetch_and_parse(client, &url, None, None, None, &options)
            .map(|feed| feed.version)
            .unwrap_err()
            .to_string();

        assert!(
            message.contains("Response body exceeds the limit of 10 bytes"),
            "{message}"
        );
        mock.assert();
    }

    #[expect(
        clippy::significant_drop_tightening,
        reason = "the mockito server must outlive the request under test"
    )]
    #[test]
    fn test_error_status_survives_oversized_body() {
        let mut server = mockito::Server::new();
        let addr = server.socket_address();
        let mock = server
            .mock("GET", "/missing")
            .with_status(404)
            .with_body("a".repeat(100))
            .expect(2)
            .create();
        let url = format!("http://public.test:{}/missing", addr.port());
        let client = || local_client(addr, Duration::from_secs(5));

        let response = client()
            .with_max_body_size(10)
            .get(&url, None, None, None)
            .unwrap();
        assert_eq!(response.status, 404);
        assert_eq!(response.body, b"aaaaaaaaaa");

        let options = crate::ParseOptions {
            limits: ParserLimits {
                max_feed_size_bytes: 10,
                ..ParserLimits::default()
            },
            ..crate::ParseOptions::default()
        };
        let message = crate::fetch_and_parse(client(), &url, None, None, None, &options)
            .map(|feed| feed.version)
            .unwrap_err()
            .to_string();
        assert!(message.contains("HTTP 404"), "{message}");
        mock.assert();
    }

    // === Timeout enforcement tests (regression for #451) ===

    #[expect(
        clippy::significant_drop_tightening,
        reason = "the mockito server must outlive the request under test"
    )]
    #[test]
    fn test_with_timeout_enforced_on_slow_response() {
        let mut server = mockito::Server::new();
        let addr = server.socket_address();

        let mock = server
            .mock("GET", "/slow")
            .with_chunked_body(|w| {
                std::thread::sleep(Duration::from_millis(500));
                w.write_all(b"too slow")
            })
            .create();

        let client = local_client(addr, Duration::from_millis(100));

        let url = format!("http://public.test:{}/slow", addr.port());
        let started = std::time::Instant::now();
        client
            .get(&url, None, None, None)
            .expect_err("a response slower than the configured 100ms timeout must fail");
        let elapsed = started.elapsed();

        // The mock sleeps 500ms before writing its body. Without the fix,
        // `self.timeout` is never passed to the request builder, so this
        // request would block for the full 500ms and succeed. Failing well
        // before that proves `with_timeout` is actually enforced on `get`.
        assert!(
            elapsed < Duration::from_millis(400),
            "request did not fail until {elapsed:?}; timeout was not enforced"
        );
        mock.assert();
    }

    #[test]
    #[expect(
        clippy::significant_drop_tightening,
        reason = "the mockito server must outlive the request under test"
    )]
    fn test_with_timeout_allows_fast_response() {
        let mut server = mockito::Server::new();
        let addr = server.socket_address();

        let mock = server
            .mock("GET", "/fast")
            .with_status(200)
            .with_body("ok")
            .create();

        let client = local_client(addr, Duration::from_secs(5));

        let url = format!("http://public.test:{}/fast", addr.port());
        let response = client
            .get(&url, None, None, None)
            .expect("a response faster than the configured timeout must succeed");

        assert_eq!(response.status, 200);
        mock.assert();
    }

    // SSRF protection tests
    #[test]
    fn test_reject_localhost_url() {
        let client = FeedHttpClient::new().unwrap();
        let result = client.get("http://localhost/feed.xml", None, None, None);
        assert!(result.is_err());
        let err_msg = result.err().unwrap().to_string();
        assert!(err_msg.contains("Localhost domain not allowed"));
    }

    #[test]
    fn test_reject_private_ip() {
        let client = FeedHttpClient::new().unwrap();
        let result = client.get("http://192.168.1.1/feed.xml", None, None, None);
        assert!(result.is_err());
        let err_msg = result.err().unwrap().to_string();
        assert!(err_msg.contains("Private IP address not allowed"));
    }

    #[test]
    fn test_reject_metadata_endpoint() {
        let client = FeedHttpClient::new().unwrap();
        let result = client.get("http://169.254.169.254/latest/meta-data/", None, None, None);
        assert!(result.is_err());
        let err_msg = result.err().unwrap().to_string();
        // Should be rejected as AWS metadata endpoint or link-local
        assert!(err_msg.contains("metadata") || err_msg.contains("Link-local"));
    }

    #[test]
    fn test_reject_file_scheme() {
        let client = FeedHttpClient::new().unwrap();
        let result = client.get("file:///etc/passwd", None, None, None);
        assert!(result.is_err());
        let err_msg = result.err().unwrap().to_string();
        assert!(err_msg.contains("Unsupported URL scheme"));
    }

    #[test]
    fn test_reject_internal_domain() {
        let client = FeedHttpClient::new().unwrap();
        let result = client.get("http://server.local/feed.xml", None, None, None);
        assert!(result.is_err());
        let err_msg = result.err().unwrap().to_string();
        assert!(err_msg.contains("Internal domain TLD not allowed"));
    }

    #[test]
    fn test_insert_header_valid() {
        let mut headers = HeaderMap::new();
        let result = FeedHttpClient::insert_header(
            &mut headers,
            USER_AGENT,
            "TestBot/1.0",
            HeaderField::UserAgent,
        );
        assert!(result.is_ok());
        assert_eq!(headers.get(USER_AGENT).unwrap(), "TestBot/1.0");
    }

    #[test]
    fn test_insert_header_invalid_value() {
        let mut headers = HeaderMap::new();
        // Invalid header value with control characters
        let result = FeedHttpClient::insert_header(
            &mut headers,
            USER_AGENT,
            "Invalid\nHeader",
            HeaderField::UserAgent,
        );
        assert_matches!(
            result,
            Err(FetchError::InvalidHeader {
                name: HeaderField::UserAgent
            })
        );
        assert_eq!(
            result.unwrap_err().to_string(),
            "Invalid User-Agent header value"
        );
    }

    #[test]
    fn test_insert_header_multiple_headers() {
        let mut headers = HeaderMap::new();

        FeedHttpClient::insert_header(
            &mut headers,
            USER_AGENT,
            "TestBot/1.0",
            HeaderField::UserAgent,
        )
        .unwrap();

        FeedHttpClient::insert_header(
            &mut headers,
            IF_NONE_MATCH,
            "\"abc\"",
            HeaderField::IfNoneMatch,
        )
        .unwrap();

        assert_eq!(headers.len(), 2);
        assert_eq!(headers.get(USER_AGENT).unwrap(), "TestBot/1.0");
        assert_eq!(headers.get(IF_NONE_MATCH).unwrap(), "\"abc\"");
    }
}
