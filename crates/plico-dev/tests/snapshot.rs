use plico_dev::StateSnapshot;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Default, Serialize, Deserialize)]
struct RichState {
    entries: BTreeMap<(u32, u32), String>,
    #[serde(with = "serde_bytes")]
    bytes: Vec<u8>,
    infinity: f64,
    nan: f64,
}
#[test]
fn named_fields_allow_reordering_additions_and_removal() {
    #[derive(Serialize)]
    struct Before {
        count: u64,
        label: String,
        removed: bool,
    }
    #[derive(Deserialize, PartialEq, Debug)]
    struct After {
        label: String,
        #[serde(default)]
        added: bool,
        count: u64,
    }
    let state = StateSnapshot::encode(&Before {
        count: 42,
        label: "retained".into(),
        removed: true,
    })
    .unwrap();
    let restored: After = state.decode().unwrap();
    assert_eq!(
        restored,
        After {
            label: "retained".into(),
            added: false,
            count: 42
        }
    );
}

#[test]
fn messagepack_preserves_tuple_keys_binary_and_nonfinite_floats() {
    let saved = RichState {
        entries: BTreeMap::from([((7, 9), "checkpoint".into())]),
        bytes: vec![0, 11, 255],
        infinity: f64::INFINITY,
        nan: f64::NAN,
    };
    let state = StateSnapshot::encode(&saved).unwrap();
    let loaded = state.decode::<RichState>().unwrap();
    assert_eq!(loaded.entries, saved.entries);
    assert_eq!(loaded.bytes, saved.bytes);
    assert_eq!(loaded.infinity, saved.infinity);
    assert!(loaded.nan.is_nan());
}

#[test]
fn encoded_nil_is_not_an_absent_checkpoint() {
    let state = StateSnapshot::encode(&()).unwrap();
    assert!(!state.is_empty());
    assert_eq!(state.as_bytes(), &[0xc0]);
    state.decode::<()>().unwrap();
    assert!(StateSnapshot::default().is_empty());
}
