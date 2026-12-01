//! MyGO transfer/data_test.go, MIT, 2b2ff53d.
use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

#[test]
fn sessions_negotiate_and_freeze_without_touching_other_formats() {
    let calls = Arc::new(AtomicUsize::new(0));
    let count = calls.clone();
    let data = Data::new([
        Item::new([
            Representation::bytes(TEXT, b"one".as_slice()).unwrap(),
            Representation::lazy(HTML, move || {
                count.fetch_add(1, Ordering::SeqCst);
                Ok(b"<b>one</b>".to_vec())
            })
            .unwrap(),
        ])
        .unwrap(),
        Item::new([Representation::bytes(TEXT, b"two".as_slice()).unwrap()]).unwrap(),
    ]);
    assert_eq!(data.formats(), [TEXT, HTML]);
    assert_eq!(data.preferred(&[PNG, HTML, TEXT]), Some(HTML));
    let frozen = data.materialize(&[TEXT]).unwrap();
    assert_eq!(frozen.items().len(), 2);
    assert_eq!(frozen.read(TEXT).unwrap(), b"one\ntwo");
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    let session = data.snapshot();
    std::thread::scope(|scope| {
        for _ in 0..16 {
            scope.spawn(|| assert_eq!(session.read(HTML).unwrap(), b"<b>one</b>"));
        }
    });
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let frozen = session.materialize(&[HTML]).unwrap();
    assert_eq!(frozen.snapshot().read(HTML).unwrap(), b"<b>one</b>");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    data.snapshot().read(HTML).unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[test]
fn errors_empty_bytes_and_failed_providers_remain_distinct() {
    let n = Arc::new(AtomicUsize::new(0));
    let count = n.clone();
    let data = Data::new([Item::new([
        Representation::lazy(HTML, move || {
            count.fetch_add(1, Ordering::SeqCst);
            panic!("encoding failed")
        })
        .unwrap(),
        Representation::bytes(TEXT, Vec::new()).unwrap(),
        Representation::lazy(PNG, || {
            Err(Error::Provider {
                message: "codec failed".into(),
            })
        })
        .unwrap(),
    ])
    .unwrap()]);
    for _ in 0..2 {
        assert_eq!(
            data.materialize(&[TEXT, HTML]).err(),
            Some(Error::ProviderPanic)
        );
        assert_eq!(
            data.read(PNG),
            Err(Error::Provider {
                message: "codec failed".into()
            })
        );
    }
    assert_eq!(n.load(Ordering::SeqCst), 1);
    assert_eq!(data.read(TEXT).unwrap(), b"");
    assert_eq!(
        data.materialize(&[MARKDOWN]).err(),
        Some(Error::Unavailable)
    );
    assert!(Representation::bytes("a\nb", Vec::new()).is_err());
    let rep = Representation::bytes(TEXT, Vec::new()).unwrap();
    assert!(Item::new([rep.clone(), rep]).is_err());
}

#[cfg(any(unix, windows))]
#[test]
fn files_and_urls_preserve_item_boundaries_and_only_return_local_paths() {
    let root = std::env::temp_dir();
    let paths = [root.join("a #%.txt"), root.join("日本語.txt")];
    let data = Data::from_paths(&paths).unwrap();
    assert_eq!(data.items().len(), 2);
    assert_eq!(data.files().unwrap(), paths);
    assert!(data.urls().unwrap()[0].contains("%23%25"));
    assert!(Data::from_paths(["relative"]).is_err());
    let remote = Data::url("https://example.org/report").unwrap();
    assert_eq!(remote.read(TEXT).unwrap(), remote.read(URI_LIST).unwrap());
    assert!(remote.files().unwrap().is_empty());
    for s in ["relative", "https://example.com\nfile:///tmp/a", "\0a"] {
        assert!(Data::url(s).is_err());
    }
    let list = b"# comment\r\n\nfile://remote/tmp/a\r\nfile:///tmp/a%00b\r\n";
    let offered = Data::new([Item::new([
        Representation::bytes(URI_LIST, list.as_slice()).unwrap()
    ])
    .unwrap()]);
    assert_eq!(offered.urls().unwrap().len(), 2);
    assert!(offered.files().unwrap().is_empty());
}
