//
// (C) Copyright Pasqal SAS 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

use super::encode;
use std::io::Write;
use std::process::{Command, Stdio};

/// Decodes `cred` with the `unmunge` CLI as the current user.
fn unmunge(cred: &str) -> std::process::Output {
    let mut child = Command::new("unmunge")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("unmunge should be installed");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(cred.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn current_uid() -> u32 {
    let out = Command::new("id").arg("-u").output().unwrap();
    String::from_utf8(out.stdout)
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

#[test]
#[ignore = "needs a running munged and the unmunge CLI"]
fn uid_restriction_limits_who_can_decode() {
    let uid = current_uid();

    let own = encode(b"", Some(uid)).expect("encode restricted to own uid");
    assert!(unmunge(&own).status.success());

    let other = encode(b"", Some(uid + 1)).expect("encode restricted to other uid");
    let out = unmunge(&other);
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("Unauthorized"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
