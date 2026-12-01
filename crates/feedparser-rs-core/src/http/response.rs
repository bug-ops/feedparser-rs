use std::collections::HashMap;

/// HTTP response from feed fetch
#[derive(Debug, Clone)]
pub struct FeedHttpResponse {
    /// HTTP status code
    pub status: u16,
    /// Final URL after redirects
    pub url: String,
    /// Response headers
    pub headers: HashMap<String, String>,
    /// Response body
    pub body: Vec<u8>,
    /// `ETag` header value
    pub etag: Option<String>,
    /// Last-Modified header value
    pub last_modified: Option<String>,
    /// Content-Type header value
    pub content_type: Option<String>,
}
