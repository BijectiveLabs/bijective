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

//! Manifest to a container composition, deterministically.
//!
//! The same manifest that produces the init-system units produces this file, so the two cannot
//! describe different nodes. The confinement the units state is stated again here: a read-only
//! root, no new privileges, no capability, a memory bound and a stop timeout. Strings are written
//! as JSON, which YAML reads as written.

use std::collections::{BTreeMap, BTreeSet};

use crate::manifest::{Deployment, Program, ProgramClass};

const CREDENTIALS_DIRECTORY: &str = "/run/secrets";

/// The image's entry step for a program that bounds work in a cgroup subtree of its own. A
/// container is given none, so the step makes one, hands it to the program's user and drops every
/// privilege before the program runs (`crates/deployment/container/bijective-cgroup-delegate`).
const DELEGATE: &str = "/opt/bijective/bin/bijective-cgroup-delegate";

/// The subtree the entry step makes. Inside a container it is not the operator's choice.
const DELEGATED_ROOT: &str = "/sys/fs/cgroup/bijective";

/// What the entry step needs and nothing more: remount the container's cgroup tree writable,
/// give a subtree to the program's user, change to that user, and empty the bounding set so no
/// later program can regain a capability.
const DELEGATE_CAPABILITIES: [&str; 5] = ["CHOWN", "SETGID", "SETPCAP", "SETUID", "SYS_ADMIN"];

fn quoted(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_else(|_| "\"\"".to_string())
}

/// A volume name from the whole path, so two paths never share one:
/// `/var/lib/bijective/store` becomes `var-lib-bijective-store`.
fn volume_name(path: &str) -> String {
    path.split('/').filter(|part| !part.is_empty()).collect::<Vec<_>>().join("-")
}

/// `name:path` as the manifest declares a credential.
fn credential(entry: &str) -> (&str, &str) {
    entry.split_once(':').unwrap_or((entry, ""))
}

/// The composition text for every program in `deployment`. Checks are not services: they are
/// scheduled work, which a container host schedules itself.
#[must_use]
pub fn compose(deployment: &Deployment) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "# Generated from the deployment manifest ({}). Do not edit.\n",
        deployment.platform_version
    ));
    out.push_str("name: bijective\nservices:\n");

    let mut programs: Vec<&Program> = deployment.programs.iter().collect();
    programs.sort_by(|a, b| a.name.cmp(&b.name));
    let mut volumes = BTreeSet::new();
    let mut secrets = BTreeMap::new();
    for program in programs {
        out.push_str(&service(program, &deployment.platform_version));
        out.push('\n');
        volumes.extend(program.writes.iter().map(|path| volume_name(path)));
        for entry in &program.credentials {
            let (name, path) = credential(entry);
            secrets.insert(name.to_string(), path.to_string());
        }
    }

    out.push_str("volumes:\n");
    for name in &volumes {
        out.push_str(&format!("  {name}: {{}}\n"));
    }
    if !secrets.is_empty() {
        out.push_str("\nsecrets:\n");
        for (name, path) in &secrets {
            out.push_str(&format!("  {name}:\n    file: {}\n", quoted(path)));
        }
    }
    out
}

fn service(program: &Program, platform_version: &str) -> String {
    let mut out = format!("  {}:\n", program.name);
    out.push_str(&format!("    image: ${{BIJECTIVE_IMAGE:-bijective:{platform_version}}}\n"));
    out.push_str(&invocation(program));

    if !program.after.is_empty() {
        let mut after: Vec<&str> = program.after.iter().map(String::as_str).collect();
        after.sort_unstable();
        out.push_str("    depends_on:\n");
        for name in after {
            out.push_str(&format!("      {name}:\n        condition: service_started\n"));
        }
    }

    // Restart is never evidence of readiness. The control engine comes back halted.
    out.push_str("    restart: on-failure\n");
    out.push_str(&format!("    stop_grace_period: {}s\n", program.stop_timeout_seconds));
    out.push_str(&format!("    mem_limit: {}m\n", program.memory_max_mb));
    out.push_str("    read_only: true\n    tmpfs:\n      - /tmp\n");
    out.push_str("    cap_drop:\n      - ALL\n    security_opt:\n      - no-new-privileges:true\n");
    if program.delegates_cgroup {
        out.push_str(&delegation());
    }
    out.push_str(&mounts(program));
    if program.class == ProgramClass::Operational {
        out.push_str("    profiles: [\"operational\"]\n");
    }
    out
}

/// The entrypoint and command. A delegating program runs behind the entry step, under the subtree
/// that step makes.
fn invocation(program: &Program) -> String {
    let mut entrypoint = Vec::new();
    if program.delegates_cgroup {
        entrypoint.push(quoted(DELEGATE));
    }
    entrypoint.push(quoted(&program.binary));
    let arguments: Vec<String> = program
        .arguments
        .iter()
        .map(|argument| {
            if program.delegates_cgroup {
                quoted(&argument.replace("${BIJECTIVE_CGROUP_ROOT}", DELEGATED_ROOT))
            } else {
                quoted(argument)
            }
        })
        .collect();
    format!(
        "    entrypoint: [{}]\n    command: [{}]\n",
        entrypoint.join(", "),
        arguments.join(", ")
    )
}

/// Root at start with the capabilities the entry step spends, and none once it is done. AppArmor
/// confinement is lifted because the container default denies the remount: the entry step is the
/// only code that runs before the privileges are dropped, and it is part of the image.
fn delegation() -> String {
    let mut out =
        String::from("      - apparmor=unconfined\n    user: \"0\"\n    cgroup: private\n");
    out.push_str("    cap_add:\n");
    for capability in DELEGATE_CAPABILITIES {
        out.push_str(&format!("      - {capability}\n"));
    }
    out
}

fn mounts(program: &Program) -> String {
    let mut out = String::new();
    let mut writes: Vec<&str> = program.writes.iter().map(String::as_str).collect();
    writes.sort_unstable();
    writes.dedup();
    if !writes.is_empty() {
        out.push_str("    volumes:\n");
        for path in writes {
            out.push_str(&format!("      - {}:{path}\n", volume_name(path)));
        }
    }
    let mut names: Vec<&str> = program.credentials.iter().map(|c| credential(c).0).collect();
    names.sort_unstable();
    if !names.is_empty() {
        out.push_str("    secrets:\n");
        for name in names {
            out.push_str(&format!("      - {name}\n"));
        }
        out.push_str(&format!(
            "    environment:\n      CREDENTIALS_DIRECTORY: {CREDENTIALS_DIRECTORY}\n"
        ));
    }
    out
}
