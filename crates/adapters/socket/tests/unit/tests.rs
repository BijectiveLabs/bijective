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

// Copyright 2026 Bijective Labs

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
    let failed = attempt("ws://bijective.invalid:80/").err().expect("no connection");
    assert!(matches!(failed, SocketError::Resolve(_)), "{failed:?}");
    assert!(matches!(failed.fault(), LinkFault::NameNotResolved { .. }));
}

/// A port nothing listens on, found by binding it and letting it go.
#[test]
fn a_refused_connection_is_classified_as_refused() {
    let port =
        std::net::TcpListener::bind("127.0.0.1:0").expect("bind").local_addr().unwrap().port();
    let failed = attempt(&format!("ws://127.0.0.1:{port}/")).err().expect("no connection");
    assert!(matches!(failed.fault(), LinkFault::Refused { .. }), "{failed:?}");
}

#[test]
fn every_class_reads_as_the_cause_an_operator_fixes() {
    assert_eq!(SocketError::TimedOut.fault(), LinkFault::TimedOut);
    assert!(matches!(SocketError::Tls("x".into()).fault(), LinkFault::Tls { .. }));
    assert!(matches!(SocketError::Handshake("x".into()).fault(), LinkFault::Upgrade { .. }));
    assert!(matches!(SocketError::Send("x".into()).fault(), LinkFault::Other { .. }));
}
