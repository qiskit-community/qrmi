// This code is part of Qiskit.
//
// (C) Copyright Pasqal 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

use super::super::config::*;

fn load_json(tag: &str, resource_fields: &str) -> crate::Result<Config> {
    let path =
        std::env::temp_dir().join(format!("qrmi_config_{}_{}.json", tag, std::process::id()));
    let json = format!(
        r#"{{"resources": [{{"name": "r1", "type": "pasqal-local", {}}}]}}"#,
        resource_fields
    );
    std::fs::write(&path, json).unwrap();
    let result = Config::load(path.to_str().unwrap());
    std::fs::remove_file(&path).unwrap();
    result
}

#[test]
fn immutable_keys_default_empty() {
    let config = load_json("default", r#""environment": {}"#).unwrap();
    assert!(config.resource_map["r1"].immutable_keys.is_empty());
}

#[test]
fn immutable_keys_parsed() {
    let config = load_json(
        "parsed",
        r#""environment": {"QRMI_SECURITY_PARAM": "safe"},
            "immutable_keys": ["QRMI_SECURITY_PARAM", "QRMI_SECURITY_PARAM"]"#,
    )
    .unwrap();
    // Duplicates are preserved as-is.
    assert_eq!(
        config.resource_map["r1"].immutable_keys,
        vec!["QRMI_SECURITY_PARAM", "QRMI_SECURITY_PARAM"]
    );
}

#[test]
fn immutable_key_without_value_fails() {
    let Err(err) = load_json(
        "novalue",
        r#""environment": {}, "immutable_keys": ["QRMI_SECURITY_PARAM"]"#,
    ) else {
        panic!("expected a configuration error");
    };
    assert!(matches!(err, QrmiError::InvalidConfig(_)), "{err:?}");
    let err = err.to_string();
    assert!(err.contains("QRMI_SECURITY_PARAM"), "{err}");
    assert!(err.contains("r1"), "{err}");
}
