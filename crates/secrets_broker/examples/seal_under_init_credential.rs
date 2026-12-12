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

//! Seal a keystore under the key the init system will hand the service.
//! The service opens its keystore with the init credential. Sealing under anything else fails only at start-up on the operator's node.
//! Takes `name=value` pairs after the keystore path. Operator tool, never a service.

use bijective_secrets_broker::{
    DeclaredSource, InitCredentialSource, KeySource, keystore::Keystore,
};

fn main() -> std::process::ExitCode {
    let mut args = std::env::args().skip(1);
    let (Some(out), Some(credential)) = (args.next(), args.next()) else {
        eprintln!(
            "usage: seal_under_init_credential <keystore-path> <credential-name> name=value..."
        );
        return std::process::ExitCode::from(2);
    };

    let key = match InitCredentialSource::declared(&credential).unwrap_key() {
        Ok(k) => k,
        Err(e) => {
            eprintln!("the init credential could not be resolved: {e}");
            return std::process::ExitCode::FAILURE;
        }
    };

    let mut store = Keystore::new();
    for pair in args {
        let Some((name, value)) = pair.split_once('=') else {
            eprintln!("{pair} is not name=value");
            return std::process::ExitCode::from(2);
        };
        store.put(name, value.as_bytes().to_vec());
    }

    let salt = {
        use std::io::Read as _;
        let Ok(file) = std::fs::File::open("/dev/urandom") else {
            eprintln!("no system randomness available");
            return std::process::ExitCode::FAILURE;
        };
        let mut buf = Vec::with_capacity(16);
        if let Err(e) = file.take(16).read_to_end(&mut buf) {
            eprintln!("could not read randomness: {e}");
            return std::process::ExitCode::FAILURE;
        }
        if buf.len() != 16 {
            eprintln!("short read from system randomness");
            return std::process::ExitCode::FAILURE;
        }
        buf
    };
    match store.seal(&key, DeclaredSource::InitCredential, &salt) {
        Ok(bytes) => match std::fs::write(&out, bytes) {
            Ok(()) => {
                println!("sealed {} entr(ies) into {out}", store.len());
                std::process::ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("could not write {out}: {e}");
                std::process::ExitCode::FAILURE
            }
        },
        Err(e) => {
            eprintln!("could not seal: {e:?}");
            std::process::ExitCode::FAILURE
        }
    }
}
