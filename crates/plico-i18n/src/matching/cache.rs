use hashbrown::{Equivalent, HashMap};
use std::sync::{LazyLock, Mutex};

#[derive(Hash, PartialEq, Eq)]
struct Lists<T> {
    preferred: T,
    supported: T,
}

type OwnedLists = Lists<Box<[Box<str>]>>;
type Query<'a> = Lists<&'a [&'a str]>;

impl Equivalent<OwnedLists> for Query<'_> {
    fn equivalent(&self, key: &OwnedLists) -> bool {
        fn same(borrowed: &[&str], owned: &[Box<str>]) -> bool {
            borrowed.iter().copied().eq(owned.iter().map(AsRef::as_ref))
        }
        same(self.preferred, &key.preferred) && same(self.supported, &key.supported)
    }
}

pub(super) fn lookup(preferred: &[&str], supported: &[&str]) -> Option<usize> {
    static CACHE: LazyLock<Mutex<HashMap<OwnedLists, Option<usize>>>> =
        LazyLock::new(Mutex::default);
    let query = Lists {
        preferred,
        supported,
    };
    if let Some(&result) = CACHE.lock().unwrap().get(&query) {
        return result;
    }
    let result = super::choose(preferred, supported);
    let mut cache = CACHE.lock().unwrap();
    if cache.len() < 256 {
        let copy = |list: &[&str]| list.iter().map(|&s| Box::<str>::from(s)).collect();
        cache.insert(
            Lists {
                preferred: copy(preferred),
                supported: copy(supported),
            },
            result,
        );
    }
    result
}
