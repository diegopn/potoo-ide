use super::super::execution_reply_is_current;

#[test]
fn old_file_picker_reply_is_rejected_after_a_new_execution_starts() {
    assert!(!execution_reply_is_current(41, Some(42)));
    assert!(execution_reply_is_current(42, Some(42)));
}
