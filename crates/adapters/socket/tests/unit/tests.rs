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

//! Addresses and the venue answer to the deflate offer.

use super::*;

#[test]
fn an_address_names_its_host_port_and_resource() {
    let target = Target::parse("wss://stream.example.com/v5/public?x=1").expect("parsed");
    assert!(target.secure);
    assert_eq!((target.host.as_str(), target.port), ("stream.example.com", 443));
    assert_eq!(target.authority, "stream.example.com");
    assert_eq!(target.resource, "/v5/public?x=1");
    let local = Target::parse("ws://127.0.0.1:9001/ws").expect("parsed");
    assert!(!local.secure);
    assert_eq!((local.port, local.authority.as_str()), (9001, "127.0.0.1:9001"));
    assert!(matches!(Target::parse("https://example.com"), Err(SocketError::Address(_))));
}

#[test]
fn no_extension_is_a_plain_connection_and_deflate_is_read_with_its_parameters() {
    assert_eq!(accepted_deflate(None), Ok(None));
    assert_eq!(accepted_deflate(Some("")), Ok(None));
    let accepted = accepted_deflate(Some("permessage-deflate; server_no_context_takeover"))
        .expect("readable")
        .expect("deflate");
    assert!(accepted.server_no_context_takeover);
}

#[test]
fn an_extension_not_offered_fails_the_connection() {
    let answered = accepted_deflate(Some("x-webkit-deflate-frame"));
    assert!(matches!(answered, Err(SocketError::Handshake(_))), "{answered:?}");
}

fn attempt(url: &str) -> Result<Socket, SocketError> {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("rt");
    let limits = Limits { connect_timeout: Duration::from_secs(5), max_message_bytes: 1024 };
    runtime.block_on(connect(url, limits))
}

/// `.invalid` never resolves (RFC 2606), with or without a network.
#[test]
fn a_host_name_that_does_not_resolve_is_classified_as_such() {
    let failed = attempt("ws://bijective.invalid:80/").expect_err("no connection");
    assert!(matches!(failed, SocketError::Resolve(_)), "{failed:?}");
    assert!(matches!(failed.fault(), LinkFault::NameNotResolved { .. }));
}

/// A port nothing listens on, found by binding it and letting it go.
#[test]
fn a_refused_connection_is_classified_as_refused() {
    let port =
        std::net::TcpListener::bind("127.0.0.1:0").expect("bind").local_addr().unwrap().port();
    let failed = attempt(&format!("ws://127.0.0.1:{port}/")).expect_err("no connection");
    assert!(matches!(failed.fault(), LinkFault::Refused { .. }), "{failed:?}");
}

#[test]
fn every_class_reads_as_the_cause_an_operator_fixes() {
    assert_eq!(SocketError::TimedOut.fault(), LinkFault::TimedOut);
    assert!(matches!(SocketError::Tls("x".into()).fault(), LinkFault::Tls { .. }));
    assert!(matches!(SocketError::Handshake("x".into()).fault(), LinkFault::Upgrade { .. }));
    assert!(matches!(SocketError::Send("x".into()).fault(), LinkFault::Other { .. }));
}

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
    let result = Target::parse("wss:///");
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
    let err =
        accepted_deflate(Some("permessage-deflate; unknown_param=1")).expect_err("should fail");
    assert!(matches!(err, SocketError::Handshake(_)));
}

#[test]
fn accepted_deflate_rejects_invalid_parameters() {
    let err = accepted_deflate(Some("permessage-deflate; client_max_window_bits=999"))
        .expect_err("should fail");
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
    assert!(
        format!("{}", SocketError::Handshake("hs error".into()))
            .contains("websocket upgrade failed")
    );
}

#[tokio::test]
async fn connect_times_out_on_unreachable() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let url = format!("ws://127.0.0.1:{port}/");
    let err = connect(&url, test_limits()).await.expect_err("should fail");
    assert!(matches!(
        err,
        SocketError::Refused(_) | SocketError::TimedOut | SocketError::Connect(_)
    ));
}

#[tokio::test]
async fn connect_fails_on_invalid_url() {
    let err = connect("not-a-url", test_limits()).await.expect_err("should fail");
    assert!(matches!(err, SocketError::Address(_)));
}

#[tokio::test]
async fn tls_config_caches_result() {
    let cfg1 = tls_config().expect("first config");
    let cfg2 = tls_config().expect("second config");
    assert!(Arc::ptr_eq(&cfg1, &cfg2), "tls_config should cache the result");
}

#[tokio::test]
async fn connect_and_exchange_frames_over_local_ws() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("accept");
        let mut buf = [0u8; 2048];
        let n = stream.read(&mut buf).await.expect("read req");
        let req = String::from_utf8_lossy(&buf[..n]);
        let key = req
            .lines()
            .find_map(|l| {
                l.strip_prefix("Sec-WebSocket-Key:")
                    .or_else(|| l.strip_prefix("sec-websocket-key:"))
            })
            .map(str::trim)
            .expect("ws key");
        let accept = sockudo_ws::handshake::generate_accept_key(key);
        let answer = sockudo_ws::handshake::build_response(&accept, None, None);
        stream.write_all(&answer).await.expect("write resp");
        let mut ws = WebSocketStream::server(stream, Config::default());
        let msg = ws.next().await.expect("frame").expect("ok");
        assert!(matches!(msg, Message::Text(_)));
        ws.send(Message::Text(Bytes::from_static(b"pong-text"))).await.expect("send text");
        ws.send(Message::Binary(Bytes::from_static(b"\x01\x02"))).await.expect("send bin");
        let _ = ws.close(1000, "").await;
    });

    let mut sock = connect(&format!("ws://127.0.0.1:{port}/stream?x=1"), test_limits())
        .await
        .expect("connected");
    assert!(format!("{sock:?}").contains("Plain"));
    sock.send_text("hello".to_string()).await.expect("send_text");
    assert_eq!(sock.next().await, Inbound::Text("pong-text".into()));
    assert_eq!(sock.next().await, Inbound::Binary(vec![1, 2]));
    sock.send_ping().await.ok();
    sock.close().await;
    let _ = server.await;
}

#[tokio::test]
async fn upgrade_rejects_early_close_and_bad_accept_key() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.expect("accept");
        drop(stream);
        let (mut stream2, _) = listener.accept().await.expect("accept2");
        let mut buf = [0u8; 1024];
        let _ = stream2.read(&mut buf).await;
        let resp = "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: invalid\r\n\r\n";
        let _ = stream2.write_all(resp.as_bytes()).await;
    });

    let err1 = connect(&format!("ws://127.0.0.1:{port}/"), test_limits())
        .await
        .expect_err("closed during upgrade");
    assert!(matches!(err1, SocketError::Handshake(_)));

    let err2 = connect(&format!("ws://127.0.0.1:{port}/"), test_limits())
        .await
        .expect_err("bad accept key");
    assert!(matches!(err2, SocketError::Handshake(_)));
    let _ = server.await;
}

#[test]
fn target_parse_handles_empty_host_and_query_paths() {
    assert!(matches!(Target::parse("ws://:8080/path"), Err(SocketError::Address(_))));
    let t = Target::parse("ws://example.com:8080/ws?a=1").expect("parsed");
    assert_eq!(t.authority, "example.com:8080");
    assert_eq!(t.resource, "/ws?a=1");
}
