// -------------------------------------------------------------------------------------------------
//  SPDX-License-Identifier: Apache-2.0
//  Copyright 2026 Bijective Labs
//  https://bijectivelabs.dev
//
//  Licensed under the Apache License, Version 2.0 (the "License");
//  you may not use this file except in compliance with the License.
//  You may obtain a copy of the License at http://www.apache.org/licenses/LICENSE-2.0
//
//  Unless required by applicable law or agreed to in writing, software
//  distributed under the License is distributed on an "AS IS" BASIS,
//  WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
//  See the License for the specific language governing permissions and
//  limitations under the License.
// -------------------------------------------------------------------------------------------------

//! The websocket every venue adapter connects through. TLS is verified against the host's roots,
//! and the client offers permessage-deflate (RFC 7692): a venue that accepts it sends a fraction
//! of the bytes, so a narrow link does not fall behind the venue (finding 2026-11-24). A venue that
//! declines is read uncompressed through the same type. A ping from the venue is answered with a
//! pong by the library. Text, binary, a pong to the adapter's own ping and the end of the
//! connection reach the adapter.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use bijective_venue::contract::LinkFault;
use bytes::{Bytes, BytesMut};
use futures_util::{SinkExt, StreamExt};
use sockudo_ws::deflate::parse_deflate_offer;
use sockudo_ws::{
    CompressedWebSocketStream, Config, DeflateConfig, Message, Role, WebSocketStream, handshake,
};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;

/// The client's offer: deflate, the venue free to choose its window and the client's.
const DEFLATE_OFFER: &str = "permessage-deflate; client_max_window_bits";

/// A handshake answer larger than this is not one.
const MAX_ANSWER_BYTES: usize = 16 * 1024;

/// The byte stream under the websocket: TLS for `wss`, plain TCP for `ws`.
pub trait Io: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Io for T {}
type Transport = Box<dyn Io>;

/// The bounds of one connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// From the first TCP packet to the end of the upgrade.
    pub connect_timeout: Duration,
    /// The largest message, and frame, the venue may send.
    pub max_message_bytes: usize,
}

/// Why no connection was made, or a send failed. Each carries the cause as text for the log.
#[derive(Debug, Clone, PartialEq, Eq)]
/// Name resolution is its own step, so a DNS failure is classified by where it happened rather
/// than by the wording of a system message.
pub enum SocketError {
    Address(String),
    Resolve(String),
    Refused(String),
    TimedOut,
    Connect(String),
    Tls(String),
    Handshake(String),
    Send(String),
}

impl SocketError {
    /// The class an operator reads in the data engine's readiness.
    #[must_use]
    pub fn fault(&self) -> LinkFault {
        match self {
            Self::Resolve(detail) => LinkFault::NameNotResolved { detail: detail.clone() },
            Self::Refused(detail) => LinkFault::Refused { detail: detail.clone() },
            Self::TimedOut => LinkFault::TimedOut,
            Self::Tls(detail) => LinkFault::Tls { detail: detail.clone() },
            Self::Handshake(detail) => LinkFault::Upgrade { detail: detail.clone() },
            Self::Address(detail) | Self::Connect(detail) | Self::Send(detail) => {
                LinkFault::Other { detail: detail.clone() }
            }
        }
    }
}

impl core::fmt::Display for SocketError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Address(why) => write!(f, "the address cannot be used: {why}"),
            Self::Resolve(why) => write!(f, "the host name did not resolve: {why}"),
            Self::Refused(why) => write!(f, "the connection was refused: {why}"),
            Self::TimedOut => write!(f, "no connection: timed out"),
            Self::Connect(why) => write!(f, "no connection: {why}"),
            Self::Tls(why) => write!(f, "TLS failed: {why}"),
            Self::Handshake(why) => write!(f, "the websocket upgrade failed: {why}"),
            Self::Send(why) => write!(f, "a message could not be sent: {why}"),
        }
    }
}

impl std::error::Error for SocketError {}

/// What the venue sent, or the end of the connection, whatever ended it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inbound {
    Text(String),
    Binary(Vec<u8>),
    /// The answer to a ping this client sent.
    Pong,
    Closed,
}

enum Stream {
    Plain(Box<WebSocketStream<Transport>>),
    Compressed(Box<CompressedWebSocketStream<Transport>>),
}

impl core::fmt::Debug for Stream {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Plain(_) => f.debug_tuple("Plain").finish(),
            Self::Compressed(_) => f.debug_tuple("Compressed").finish(),
        }
    }
}

/// One open connection.
#[derive(Debug)]
pub struct Socket {
    stream: Stream,
}

impl Socket {
    /// Whether the venue accepted permessage-deflate.
    #[must_use]
    pub fn is_compressed(&self) -> bool {
        matches!(self.stream, Stream::Compressed(_))
    }

    /// Sends `text` as one text message.
    ///
    /// # Errors
    /// `SocketError::Send` when the connection can no longer carry it.
    pub async fn send_text(&mut self, text: String) -> Result<(), SocketError> {
        let sent = match &mut self.stream {
            Stream::Plain(ws) => ws.send(Message::Text(Bytes::from(text))).await,
            Stream::Compressed(ws) => ws.send(Message::Text(Bytes::from(text))).await,
        };
        sent.map_err(|e| SocketError::Send(e.to_string()))
    }

    /// The next message. A ping is answered and not returned. A close, an error or the end of the
    /// stream are all `Closed`: the venue's state is then unknown and the session rebuilds it.
    pub async fn next(&mut self) -> Inbound {
        loop {
            let read = match &mut self.stream {
                Stream::Plain(ws) => ws.next().await,
                Stream::Compressed(ws) => ws.next().await,
            };
            match read {
                Some(Ok(Message::Text(bytes))) => {
                    return String::from_utf8(bytes.to_vec())
                        .map_or(Inbound::Closed, Inbound::Text);
                }
                Some(Ok(Message::Binary(bytes))) => return Inbound::Binary(bytes.to_vec()),
                Some(Ok(Message::Pong(_))) => return Inbound::Pong,
                Some(Ok(Message::Ping(_))) => {}
                Some(Ok(Message::Close(_)) | Err(_)) | None => return Inbound::Closed,
            }
        }
    }

    /// Sends a ping, for a venue whose liveness the adapter checks by the pong.
    ///
    /// # Errors
    /// `SocketError::Send` when the connection can no longer carry it.
    pub async fn send_ping(&mut self) -> Result<(), SocketError> {
        let sent = match &mut self.stream {
            Stream::Plain(ws) => ws.send(Message::Ping(Bytes::new())).await,
            Stream::Compressed(ws) => ws.send(Message::Ping(Bytes::new())).await,
        };
        sent.map_err(|e| SocketError::Send(e.to_string()))
    }

    /// Sends a normal close. A connection that already failed has nothing to close.
    pub async fn close(&mut self) {
        let _ = match &mut self.stream {
            Stream::Plain(ws) => SinkExt::close(ws.as_mut()).await,
            Stream::Compressed(ws) => SinkExt::close(ws.as_mut()).await,
        };
    }
}

/// Opens `url` (`wss://` or `ws://`) within `limits.connect_timeout`.
///
/// # Errors
/// The `SocketError` that names the step that failed.
pub async fn connect(url: &str, limits: Limits) -> Result<Socket, SocketError> {
    tokio::time::timeout(limits.connect_timeout, open(url, limits))
        .await
        .map_err(|_| SocketError::TimedOut)?
}

/// The connected TCP stream, with each failure in its class: resolution, refusal, or other.
async fn reach(target: &Target) -> Result<TcpStream, SocketError> {
    let addresses: Vec<std::net::SocketAddr> =
        tokio::net::lookup_host((target.host.as_str(), target.port))
            .await
            .map_err(|e| SocketError::Resolve(e.to_string()))?
            .collect();
    if addresses.is_empty() {
        return Err(SocketError::Resolve(format!("{} has no address", target.host)));
    }
    TcpStream::connect(addresses.as_slice()).await.map_err(|e| match e.kind() {
        std::io::ErrorKind::ConnectionRefused => SocketError::Refused(e.to_string()),
        std::io::ErrorKind::TimedOut => SocketError::TimedOut,
        _ => SocketError::Connect(e.to_string()),
    })
}

async fn open(url: &str, limits: Limits) -> Result<Socket, SocketError> {
    let target = Target::parse(url)?;
    let tcp = reach(&target).await?;
    // A venue frame waits on no coalescing timer.
    let _ = tcp.set_nodelay(true);
    let mut io: Transport =
        if target.secure { Box::new(tls(tcp, &target.host).await?) } else { Box::new(tcp) };
    let (extensions, leftover) = upgrade(&mut io, &target).await?;
    let config = Config::builder()
        .max_message_size(limits.max_message_bytes)
        .max_frame_size(limits.max_message_bytes)
        .validate_text_utf8(true)
        .build();
    let stream = match accepted_deflate(extensions.as_deref())? {
        Some(deflate) => Stream::Compressed(Box::new(
            CompressedWebSocketStream::client_with_leftover(io, config, deflate, leftover),
        )),
        None => Stream::Plain(Box::new(WebSocketStream::from_raw_with_leftover(
            io,
            Role::Client,
            config,
            leftover,
        ))),
    };
    Ok(Socket { stream })
}

/// Where to connect, from a `ws` or `wss` address.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Target {
    secure: bool,
    host: String,
    port: u16,
    /// The `Host` header: the host, and the port when it is not the scheme's own.
    authority: String,
    /// Path and query.
    resource: String,
}

impl Target {
    fn parse(url: &str) -> Result<Self, SocketError> {
        let parsed = url::Url::parse(url).map_err(|e| SocketError::Address(e.to_string()))?;
        let secure = match parsed.scheme() {
            "wss" => true,
            "ws" => false,
            other => return Err(SocketError::Address(format!("{other} is not ws or wss"))),
        };
        let host = parsed.host_str().filter(|h| !h.is_empty()).ok_or_else(|| SocketError::Address("no host".into()))?;
        let port = parsed.port_or_known_default().unwrap_or(if secure { 443 } else { 80 });
        let authority = match parsed.port() {
            Some(port) => format!("{host}:{port}"),
            None => host.to_string(),
        };
        let resource = match parsed.query() {
            Some(query) => format!("{}?{query}", parsed.path()),
            None => parsed.path().to_string(),
        };
        Ok(Self { secure, host: host.to_string(), port, authority, resource })
    }
}

/// The TLS configuration, built once: the host's roots and the ring provider every adapter uses.
fn tls_config() -> Result<Arc<rustls::ClientConfig>, SocketError> {
    static CONFIG: OnceLock<Result<Arc<rustls::ClientConfig>, SocketError>> = OnceLock::new();
    CONFIG
        .get_or_init(|| {
            let mut roots = rustls::RootCertStore::empty();
            for cert in rustls_native_certs::load_native_certs().certs {
                let _ = roots.add(cert);
            }
            if roots.is_empty() {
                return Err(SocketError::Tls("this host holds no root certificate".into()));
            }
            let provider = Arc::new(rustls::crypto::ring::default_provider());
            let config = rustls::ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .map_err(|e| SocketError::Tls(e.to_string()))?
                .with_root_certificates(roots)
                .with_no_client_auth();
            Ok(Arc::new(config))
        })
        .clone()
}

async fn tls(
    tcp: TcpStream,
    host: &str,
) -> Result<tokio_rustls::client::TlsStream<TcpStream>, SocketError> {
    let name = rustls::pki_types::ServerName::try_from(host.to_string())
        .map_err(|e| SocketError::Tls(e.to_string()))?;
    tokio_rustls::TlsConnector::from(tls_config()?)
        .connect(name, tcp)
        .await
        .map_err(|e| SocketError::Tls(e.to_string()))
}

/// The upgrade: the request with the deflate offer, and the venue's answer checked. Answers the
/// extensions the venue accepted and any frame bytes read with the answer.
async fn upgrade(
    io: &mut Transport,
    target: &Target,
) -> Result<(Option<String>, Option<Bytes>), SocketError> {
    let handshake_failed = |why: String| SocketError::Handshake(why);
    let key = handshake::generate_key();
    let request = handshake::build_request_with_headers(
        &target.authority,
        &target.resource,
        &key,
        None,
        Some(DEFLATE_OFFER),
        None,
    )
    .map_err(|e| handshake_failed(e.to_string()))?;
    io.write_all(&request).await.map_err(|e| handshake_failed(e.to_string()))?;
    io.flush().await.map_err(|e| handshake_failed(e.to_string()))?;
    let mut buffer = BytesMut::with_capacity(4096);
    loop {
        if buffer.len() > MAX_ANSWER_BYTES {
            return Err(handshake_failed("the answer is too large".into()));
        }
        let read = io.read_buf(&mut buffer).await.map_err(|e| handshake_failed(e.to_string()))?;
        if read == 0 {
            return Err(handshake_failed("the venue closed during the upgrade".into()));
        }
        let parsed =
            handshake::parse_response(&buffer).map_err(|e| handshake_failed(e.to_string()))?;
        let Some((answer, consumed)) = parsed else { continue };
        let accept = answer.accept.ok_or_else(|| handshake_failed("no accept key".into()))?;
        if !handshake::validate_accept_key(&key, accept) {
            return Err(handshake_failed("the accept key does not match".into()));
        }
        let extensions = answer.extensions.map(str::to_string);
        let leftover =
            (consumed < buffer.len()).then(|| Bytes::copy_from_slice(&buffer[consumed..]));
        return Ok((extensions, leftover));
    }
}

/// The deflate parameters the venue accepted. An extension the client did not offer, or deflate
/// parameters it cannot honour, fail the connection: the frames that follow could not be read.
fn accepted_deflate(extensions: Option<&str>) -> Result<Option<DeflateConfig>, SocketError> {
    let Some(extensions) = extensions.map(str::trim).filter(|e| !e.is_empty()) else {
        return Ok(None);
    };
    let unreadable = || {
        SocketError::Handshake(format!("the venue accepted an extension not offered: {extensions}"))
    };
    let params = parse_deflate_offer(extensions).ok_or_else(unreadable)?;
    DeflateConfig::from_params(&params).map(Some).map_err(|_| unreadable())
}

#[cfg(test)]
#[path = "../tests/unit/tests.rs"]
mod tests;

#[cfg(test)]
mod unit_tests {
    use super::*;
    use std::time::Duration;
    use tokio::net::TcpListener;

    fn test_limits() -> Limits {
        Limits { connect_timeout: Duration::from_secs(5), max_message_bytes: 1024 }
    }

    #[test]
    fn target_parse_rejects_invalid_scheme() {
        assert!(matches!(Target::parse("http://example.com"), Err(SocketError::Address(_))));
        assert!(matches!(Target::parse("ftp://example.com"), Err(SocketError::Address(_))));
    }

    #[test]
    fn target_parse_handles_default_ports() {
        let wss = Target::parse("wss://example.com/path").expect("parsed");
        assert_eq!(wss.port, 443);
        let ws = Target::parse("ws://example.com/path").expect("parsed");
        assert_eq!(ws.port, 80);
    }

    #[test]
    fn target_parse_explicit_port_overrides_default() {
        let target = Target::parse("wss://example.com:9443/path").expect("parsed");
        assert_eq!(target.port, 9443);
        assert_eq!(target.authority, "example.com:9443");
    }

    #[test]
    fn target_parse_empty_host_is_error() {
        // URL with empty authority (no host) - three slashes
        let result = Target::parse("wss:///");
        eprintln!("Result for wss:///: {:?}", result);
        assert!(matches!(result, Err(SocketError::Address(_))));
    }

    #[test]
    fn socket_error_fault_mapping_complete() {
        assert_eq!(SocketError::Address("x".into()).fault(), LinkFault::Other { detail: "x".into() });
        assert_eq!(SocketError::Connect("x".into()).fault(), LinkFault::Other { detail: "x".into() });
        assert_eq!(SocketError::Send("x".into()).fault(), LinkFault::Other { detail: "x".into() });
    }

    #[test]
    fn accepted_deflate_rejects_unknown_extension() {
        let err = accepted_deflate(Some("permessage-deflate; unknown_param=1")).expect_err("should fail");
        assert!(matches!(err, SocketError::Handshake(_)));
    }

    #[test]
    fn accepted_deflate_rejects_invalid_parameters() {
        let err = accepted_deflate(Some("permessage-deflate; client_max_window_bits=999")).expect_err("should fail");
        assert!(matches!(err, SocketError::Handshake(_)));
    }

    #[test]
    fn limits_struct_creation() {
        let limits = test_limits();
        assert_eq!(limits.connect_timeout, Duration::from_secs(5));
        assert_eq!(limits.max_message_bytes, 1024);
    }

    #[test]
    fn socket_error_display_messages() {
        assert!(format!("{}", SocketError::TimedOut).contains("timed out"));
        assert!(format!("{}", SocketError::Resolve("dns fail".into())).contains("did not resolve"));
        assert!(format!("{}", SocketError::Refused("conn refused".into())).contains("refused"));
        assert!(format!("{}", SocketError::Tls("tls error".into())).contains("TLS failed"));
        assert!(format!("{}", SocketError::Handshake("hs error".into())).contains("websocket upgrade failed"));
    }

    #[tokio::test]
    async fn connect_times_out_on_unreachable() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let port = listener.local_addr().unwrap().port();
        drop(listener); // Close immediately so connection is refused
        let url = format!("ws://127.0.0.1:{port}/");
        let err = connect(&url, test_limits()).await.expect_err("should fail");
        // Connection refused or timed out depending on timing
        assert!(matches!(err, SocketError::Refused(_) | SocketError::TimedOut | SocketError::Connect(_)));
    }

    #[tokio::test]
    async fn connect_fails_on_invalid_url() {
        let err = connect("not-a-url", test_limits()).await.expect_err("should fail");
        assert!(matches!(err, SocketError::Address(_)));
    }

    #[tokio::test]
    async fn tls_config_caches_result() {
        // First call initializes the OnceLock
        let cfg1 = tls_config().expect("first config");
        // Second call should return cached value
        let cfg2 = tls_config().expect("second config");
        assert!(Arc::ptr_eq(&cfg1, &cfg2), "tls_config should cache the result");
    }
}
