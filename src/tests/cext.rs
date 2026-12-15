use super::*;

/// Reads and frees the last error, returning it as an owned String.
fn take_last_error() -> Option<String> {
    unsafe {
        let ptr = qrmi_get_last_error();
        if ptr.is_null() {
            return None;
        }
        let msg = CStr::from_ptr(ptr).to_str().unwrap().to_owned();
        qrmi_string_free(ptr);
        Some(msg)
    }
}

// Each #[test] runs on its own thread, so LAST_ERROR starts empty here.
#[test]
fn last_error_is_cleared_after_read() {
    // Discard any error left over on this thread so the test doesn't depend on thread isolation.
    let _ = take_last_error();

    let cnf = unsafe { qrmi_config_load(c"/nonexistent/qrmi_config.json".as_ptr()) };
    assert!(cnf.is_null());

    let msg = take_last_error().expect("failed call must record an error");
    assert!(msg.contains("/nonexistent/qrmi_config.json"), "{msg}");
    assert_eq!(take_last_error(), None, "error must be cleared after read");
}

#[test]
fn env_has_attribute_reads_environment_attributes() {
    let path = std::env::temp_dir().join(format!("qrmi_cext_attrs_{}.json", std::process::id()));
    std::fs::write(
        &path,
        r#"{ "resources": [ {
            "name": "ibm_kingston",
            "type": "ibm-quantum-compute-service",
            "environment": { "QRMI_IBM_QCS_IAM_APIKEY": "xxxx", "QRMI_IBM_QCS_ENDPOINT": "https://example.com" },
            "environment_attributes": { "QRMI_IBM_QCS_IAM_APIKEY": ["credential"] }
        } ] }"#,
    )
    .unwrap();
    let path_c = CString::new(path.to_str().unwrap()).unwrap();
    unsafe {
        let cnf = qrmi_config_load(path_c.as_ptr());
        assert!(!cnf.is_null());
        let has = |res: &CStr, key: &CStr, name: &CStr| {
            qrmi_config_env_has_attribute(cnf, res.as_ptr(), key.as_ptr(), name.as_ptr())
        };
        assert!(has(
            c"ibm_kingston",
            c"QRMI_IBM_QCS_IAM_APIKEY",
            c"credential"
        ));
        assert!(!has(
            c"ibm_kingston",
            c"QRMI_IBM_QCS_ENDPOINT",
            c"credential"
        ));
        assert!(!has(
            c"unknown_resource",
            c"QRMI_IBM_QCS_IAM_APIKEY",
            c"credential"
        ));
        assert!(!qrmi_config_env_has_attribute(
            cnf,
            std::ptr::null(),
            c"QRMI_IBM_QCS_IAM_APIKEY".as_ptr(),
            c"credential".as_ptr()
        ));
        qrmi_config_free(cnf);
    }
    std::fs::remove_file(path).unwrap();
}
