use super::*;

fn app() -> (tempfile::TempDir, AppDirectories) {
    let root = tempfile::tempdir().unwrap();
    let dirs = AppDirectories::isolated(root.path(), root.path());
    (root, dirs)
}

#[test]
fn unreadable_file_is_retried_and_never_overwritten() {
    let (_root, dirs) = app();
    let path = dirs.data_dir.join("preferences.json");
    fs::create_dir_all(&path).unwrap();
    let prefs = Preferences::new(&dirs);
    assert_eq!(prefs.get::<String>("theme"), None);
    assert!(prefs.keys().is_empty());
    assert!(prefs.set("window", &1).is_err());
    assert!(prefs.delete("theme").is_err());
    fs::remove_dir(&path).unwrap();
    fs::write(
        &path,
        br#"{"theme":"dark","huge":12345678901234567890123456789012345678}"#,
    )
    .unwrap();
    prefs.set("window", &1).unwrap();
    let reopened = Preferences::new(&dirs);
    assert_eq!(reopened.get::<String>("theme").as_deref(), Some("dark"));
    assert_eq!(
        reopened.get::<u128>("huge"),
        Some(12345678901234567890123456789012345678)
    );
    assert_eq!(reopened.get::<bool>("window"), None);
}

#[test]
fn invalid_json_starts_over_without_changing_anything_on_read() {
    let (_root, dirs) = app();
    fs::create_dir_all(&dirs.data_dir).unwrap();
    let path = dirs.data_dir.join("preferences.json");
    for content in ["", "null", "[]", r#"{"theme":"da"#] {
        fs::write(&path, content).unwrap();
        let prefs = Preferences::new(&dirs);
        assert!(prefs.keys().is_empty());
        assert_eq!(fs::read_to_string(&path).unwrap(), content);
        prefs.set("theme", "dark").unwrap();
        assert_eq!(prefs.keys(), ["theme"]);
        prefs.delete("theme").unwrap();
        assert!(Preferences::new(&dirs).keys().is_empty());
    }
}

#[test]
fn independent_writers_merge_and_clones_share_a_snapshot() {
    let (_root, dirs) = app();
    let prefs = Preferences::new(&dirs);
    assert!(prefs.keys().is_empty());
    assert!(!dirs.data_dir.exists());
    let barrier = std::sync::Barrier::new(8);
    std::thread::scope(|s| {
        for key in 0..8 {
            let barrier = &barrier;
            let handle = Preferences::new(&dirs);
            s.spawn(move || {
                barrier.wait();
                handle.set(&key.to_string(), &key).unwrap();
            });
        }
    });
    prefs.clone().set("enabled", &true).unwrap();
    assert_eq!(prefs.get::<bool>("enabled"), Some(true));
    for key in 0..8 {
        assert_eq!(prefs.get::<i32>(&key.to_string()), Some(key));
    }
    let unsupported = BTreeMap::from([(vec![true], 123)]);
    assert!(matches!(
        prefs.set("enabled", &unsupported),
        Err(PreferencesError::Encode { .. })
    ));
    assert_eq!(Preferences::new(&dirs).get::<bool>("enabled"), Some(true));
}
