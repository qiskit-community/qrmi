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

/// Copies a returned string array and frees it.
unsafe fn take_string_array(num: usize, arr: *mut *mut c_char) -> Vec<String> {
    let out = (0..num)
        .map(|i| CStr::from_ptr(*arr.add(i)).to_str().unwrap().to_string())
        .collect();
    assert!(matches!(
        qrmi_string_array_free(num, arr),
        ReturnCode::Success
    ));
    out
}

#[test]
fn resource_names_get_returns_and_frees_the_list() {
    let path = std::env::temp_dir().join(format!("qrmi_cext_names_{}.json", std::process::id()));
    std::fs::write(
        &path,
        r#"{ "resources": [
            { "name": "a_res", "type": "pasqal-local", "environment": {} },
            { "name": "b_res", "type": "pasqal-local", "environment": {} }
        ] }"#,
    )
    .unwrap();
    let path_c = CString::new(path.to_str().unwrap()).unwrap();
    unsafe {
        let cnf = qrmi_config_load(path_c.as_ptr());
        assert!(!cnf.is_null());
        let mut num: usize = 0;
        let mut arr: *mut *mut c_char = std::ptr::null_mut();

        let rc = qrmi_config_resource_names_get(cnf, &mut num, &mut arr);
        assert!(matches!(rc, ReturnCode::Success));
        let mut names = take_string_array(num, arr);
        names.sort();
        assert_eq!(names, vec!["a_res", "b_res"]);

        // Every output pointer is checked.
        let rc = qrmi_config_resource_names_get(cnf, std::ptr::null_mut(), &mut arr);
        assert!(matches!(rc, ReturnCode::NullPointerError));
        let rc = qrmi_config_resource_names_get(cnf, &mut num, std::ptr::null_mut());
        assert!(matches!(rc, ReturnCode::NullPointerError));

        qrmi_config_free(cnf);
    }
    std::fs::remove_file(path).unwrap();
}

#[test]
fn resource_names_get_returns_null_for_no_resources() {
    let path = std::env::temp_dir().join(format!("qrmi_cext_no_names_{}.json", std::process::id()));
    std::fs::write(&path, r#"{ "resources": [] }"#).unwrap();
    let path_c = CString::new(path.to_str().unwrap()).unwrap();
    unsafe {
        let cnf = qrmi_config_load(path_c.as_ptr());
        assert!(!cnf.is_null());
        let mut num: usize = 99;
        let mut arr: *mut *mut c_char = std::ptr::dangling_mut();
        let rc = qrmi_config_resource_names_get(cnf, &mut num, &mut arr);
        assert!(matches!(rc, ReturnCode::Success));
        assert_eq!(num, 0);
        assert!(arr.is_null());
        // An empty list frees cleanly; NULL with a non-zero size is still an error.
        assert!(matches!(
            qrmi_string_array_free(0, arr),
            ReturnCode::Success
        ));
        assert!(matches!(
            qrmi_string_array_free(1, std::ptr::null_mut()),
            ReturnCode::NullPointerError
        ));
        qrmi_config_free(cnf);
    }
    std::fs::remove_file(path).unwrap();
}

#[test]
fn resource_def_get_hands_over_env_vars_and_frees_them() {
    let path = std::env::temp_dir().join(format!("qrmi_cext_def_env_{}.json", std::process::id()));
    std::fs::write(
        &path,
        r#"{ "resources": [
            { "name": "with_env", "type": "pasqal-local",
              "environment": { "A": "1", "B": "2", "C": "3", "D": "4", "E": "5" } },
            { "name": "no_env", "type": "pasqal-local", "environment": {} }
        ] }"#,
    )
    .unwrap();
    let path_c = CString::new(path.to_str().unwrap()).unwrap();
    unsafe {
        let cnf = qrmi_config_load(path_c.as_ptr());
        assert!(!cnf.is_null());

        // Five variables (a Vec built by push() would have capacity 8).
        let def = qrmi_config_resource_def_get(cnf, c"with_env".as_ptr());
        let envs = &def.as_ref().expect("with_env is defined").environments;
        assert_eq!(envs.length, 5);
        let vars = std::slice::from_raw_parts(envs.variables, envs.length);
        let mut pairs: Vec<(String, String)> = vars
            .iter()
            .map(|kv| {
                (
                    CStr::from_ptr(kv.key).to_str().unwrap().to_string(),
                    CStr::from_ptr(kv.value).to_str().unwrap().to_string(),
                )
            })
            .collect();
        pairs.sort();
        assert_eq!(pairs[0], ("A".to_string(), "1".to_string()));
        assert_eq!(pairs[4], ("E".to_string(), "5".to_string()));
        assert!(matches!(
            qrmi_config_resource_def_free(def),
            ReturnCode::Success
        ));

        // No variables: NULL with a length of 0, freed cleanly.
        let def = qrmi_config_resource_def_get(cnf, c"no_env".as_ptr());
        let envs = &def.as_ref().expect("no_env is defined").environments;
        assert_eq!(envs.length, 0);
        assert!(envs.variables.is_null());
        assert!(matches!(
            qrmi_config_resource_def_free(def),
            ReturnCode::Success
        ));

        qrmi_config_free(cnf);
    }
    std::fs::remove_file(path).unwrap();
}
