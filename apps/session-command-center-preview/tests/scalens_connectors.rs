//! Every harness in the shipped catalog is driven through the `scalens`
//! command, and the retired connector spelling is refused, not aliased.

use serde_json::Value;
use session_command_center_preview::profiles;

fn shipped_catalog() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../plugins/scalens/assets/capability-profiles.json"
    );
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

#[test]
fn the_shipped_catalog_names_only_scalens_connectors() {
    let catalog = shipped_catalog();
    profiles::validate_document(&catalog).expect("shipped catalog is valid");
    let harnesses = catalog["harnesses"].as_object().unwrap();
    assert!(!harnesses.is_empty());
    for (name, harness) in harnesses {
        let connector = harness["connector"].as_str().unwrap();
        assert!(connector.starts_with("scalens "), "{name}: {connector}");
    }
}

#[test]
fn a_retired_connector_spelling_is_refused() {
    let catalog = shipped_catalog();
    for name in catalog["harnesses"].as_object().unwrap().keys() {
        let mut retired = catalog.clone();
        let connector = &mut retired["harnesses"][name]["connector"];
        *connector = connector
            .as_str()
            .unwrap()
            .replacen("scalens", "orch", 1)
            .into();
        profiles::validate_document(&retired).expect_err(name);
    }
}
