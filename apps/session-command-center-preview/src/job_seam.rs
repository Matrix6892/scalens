use crate::{AdapterError, SessionOperation};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DurableJobState {
    Running,
    Completed,
    Interrupted,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DurableJobRecord {
    pub native_id: String,
    pub state: DurableJobState,
    pub result_handle: Option<String>,
}

/// Replaceable seam only. The Preview ships no Claude/H00 implementation.
pub trait DurableJobAdapter {
    fn recover(&self, native_id: &str) -> Result<DurableJobRecord, AdapterError>;
}

pub fn recover_job(
    adapter: &dyn DurableJobAdapter,
    native_id: &str,
) -> Result<DurableJobRecord, AdapterError> {
    adapter.recover(native_id).map_err(|mut error| {
        error.operation = SessionOperation::Read;
        error
    })
}
