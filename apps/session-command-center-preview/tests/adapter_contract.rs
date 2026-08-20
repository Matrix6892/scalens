use std::collections::BTreeMap;

use session_command_center_preview::{
    CapabilityManifest, CapabilitySupport, NativeLocator, ProjectRef, SessionOperation,
    stable_session_id,
};

#[test]
fn same_title_never_merges_distinct_native_sessions() {
    let first = NativeLocator::new("codex", "session-1");
    let second = NativeLocator::new("codex", "session-2");

    assert_ne!(stable_session_id(&first), stable_session_id(&second));
}

#[test]
fn stable_id_encoding_has_no_component_boundary_collision() {
    let first = NativeLocator::new("codex\0ab", "c");
    let second = NativeLocator::new("codex", "ab\0c");

    assert_ne!(stable_session_id(&first), stable_session_id(&second));
}

#[test]
fn unsupported_and_unknown_operations_remain_explicit() {
    let manifest = CapabilityManifest::new(BTreeMap::from([
        (SessionOperation::Discover, CapabilitySupport::Proven),
        (SessionOperation::Resume, CapabilitySupport::Unsupported),
        (SessionOperation::Delete, CapabilitySupport::Unknown),
    ]));

    assert!(manifest.require(SessionOperation::Discover).is_ok());
    assert_eq!(
        manifest
            .require(SessionOperation::Resume)
            .unwrap_err()
            .support(),
        CapabilitySupport::Unsupported
    );
    assert_eq!(
        manifest
            .require(SessionOperation::Delete)
            .unwrap_err()
            .support(),
        CapabilitySupport::Unknown
    );
}

#[test]
fn project_reference_is_a_locator_not_a_title_filter() {
    let project = ProjectRef::new("delegate-to-opus", "/work/delegate-to-opus");

    assert_eq!(project.namespace(), "delegate-to-opus");
    assert_eq!(project.canonical_root(), "/work/delegate-to-opus");
}
