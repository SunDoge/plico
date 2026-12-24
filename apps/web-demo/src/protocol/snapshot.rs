use serde::{Deserialize, Serialize, de::DeserializeOwned};

/// Opaque, named-field MessagePack checkpoint. Empty means no checkpoint.
///
/// Field names allow Serde defaults and unknown-field handling across reloads;
/// changes to field types still require migration or an application reset.
#[derive(
    Debug,
    Default,
    Clone,
    PartialEq,
    Eq,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
#[serde(transparent)]
pub struct StateSnapshot(Vec<u8>);

impl StateSnapshot {
    pub fn encode<T: Serialize + ?Sized>(state: &T) -> Result<Self, rmp_serde::encode::Error> {
        rmp_serde::to_vec_named(state).map(Self)
    }

    pub fn decode<T: DeserializeOwned>(&self) -> Result<T, rmp_serde::decode::Error> {
        rmp_serde::from_slice(&self.0)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::StateSnapshot;
    use serde::{Deserialize, Serialize};
    use std::collections::BTreeMap;

    #[derive(Default, Serialize, Deserialize)]
    struct RichState {
        entries: BTreeMap<(u32, u32), String>,
        bytes: serde_bytes::ByteBuf,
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
            bytes: serde_bytes::ByteBuf::from(vec![0, 11, 255]),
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
}
