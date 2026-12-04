use super::build_task_result;
use crate::QrmiErrorKind;

#[test]
fn build_task_result_keeps_counter_and_adds_sequence() {
    let result = build_task_result(
        r#"{"counter": {"01": 3, "10": 1}, "other": 1}"#,
        Some("{\"seq\": 1}".to_string()),
    )
    .unwrap();
    let value: serde_json::Value = serde_json::from_str(&result.value).unwrap();
    assert_eq!(
        value,
        serde_json::json!({"counter": {"01": 3, "10": 1}, "sequence": "{\"seq\": 1}"})
    );
}

#[test]
fn build_task_result_rejects_missing_counter() {
    let err = build_task_result(r#"[{"counter": {"0": 1}}]"#, Some("s".to_string())).unwrap_err();
    assert_eq!(err.kind(), QrmiErrorKind::Other);
}

#[test]
fn build_task_result_sets_null_sequence_when_missing() {
    let result = build_task_result(r#"{"counter": {"0": 1}}"#, None).unwrap();
    let value: serde_json::Value = serde_json::from_str(&result.value).unwrap();
    assert_eq!(
        value,
        serde_json::json!({"counter": {"0": 1}, "sequence": null})
    );
}
