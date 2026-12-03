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
