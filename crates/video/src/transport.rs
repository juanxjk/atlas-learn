//! What a request gets back, and the trait the real and the fake transports implement.

/// Most bytes of an answer read, counted while reading, whatever the server says it will send.
pub const MAX_BODY_BYTES: usize = 2_000_000;

/// What the transport got back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

/// Why a request failed, without the text of the library that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportError {
    /// No connection, or the host was not found.
    Offline,
    Timeout,
    /// The connection was not secure, or the address was not a fixed one.
    Insecure,
    /// The body went over the cap.
    TooLarge,
    Other,
}

/// Fetches an address. The real one is [`crate::Https`]; tests use fakes.
pub trait Transport {
    fn get(&self, url: &str) -> Result<Response, TransportError>;
    /// Sends a small JSON body.
    fn post_json(&self, url: &str, body: &str) -> Result<Response, TransportError>;
}
