use session_command_center_preview::{
    AdapterError, DurableJobAdapter, DurableJobRecord, DurableJobState, recover_job,
};

struct FakeDurableJobs;

impl DurableJobAdapter for FakeDurableJobs {
    fn recover(&self, native_id: &str) -> Result<DurableJobRecord, AdapterError> {
        Ok(DurableJobRecord {
            native_id: native_id.into(),
            state: DurableJobState::Completed,
            result_handle: Some("fixture-result".into()),
        })
    }
}

#[test]
fn fake_job_adapter_can_be_replaced_without_changing_the_consumer_api() {
    let recovered = recover_job(&FakeDurableJobs, "job-1").unwrap();
    assert_eq!(recovered.native_id, "job-1");
    assert_eq!(recovered.state, DurableJobState::Completed);
}
