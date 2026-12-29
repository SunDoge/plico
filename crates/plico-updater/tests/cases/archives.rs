use super::*;
use std::io::Write;
use zip::{ZipWriter, write::SimpleFileOptions};

fn packed(name: &str, bytes: &[u8], member: &str) -> Feed {
    let mut value = manifest(NEW);
    value["full"] = asset(name, bytes);
    value["member"] = json!(member);
    value["executable_sha256"] = json!(sha(NEW));
    Feed::signed(&value).file(name, bytes)
}

fn bundle(symlink: bool) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default();
    zip.start_file("Notes.app/Contents/MacOS/notes.exe", opts)
        .unwrap();
    zip.write_all(NEW).unwrap();
    zip.start_file("Notes.app/Contents/Resources/icon", opts)
        .unwrap();
    zip.write_all(b"new icon").unwrap();
    zip.start_file("ignore.txt", opts).unwrap();
    zip.write_all(b"ignored").unwrap();
    if symlink {
        zip.add_symlink("Notes.app/link", "../file", opts).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn swap_the_whole_bundle_and_rollback_its_resources() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("Notes.app");
    let exe = "Contents/MacOS/notes.exe";
    fs::create_dir_all(root.join("Contents/MacOS")).unwrap();
    fs::write(root.join(exe), OLD).unwrap();
    fs::write(root.join("old-resource"), b"old").unwrap();
    let target = Installation::bundle(&root, exe).unwrap();
    let invalid = packed("notes.zip", &bundle(true), "Notes.app");
    assert!(
        invalid
            .updater()
            .check()
            .unwrap()
            .unwrap()
            .stage(&target)
            .is_err()
    );
    let feed = packed("notes.zip", &bundle(false), "Notes.app");
    let update = feed.updater().check().unwrap().unwrap();
    let installed = update.stage(&target).unwrap().install(|| Ok(())).unwrap();
    assert_eq!(fs::read(root.join(exe)).unwrap(), NEW);
    assert_eq!(
        fs::read(root.join("Contents/Resources/icon")).unwrap(),
        b"new icon"
    );
    assert!(!root.join("old-resource").exists());
    assert!(!root.join("ignore.txt").exists());
    installed.rollback().unwrap();
    assert_eq!(fs::read(root.join(exe)).unwrap(), OLD);
    assert_eq!(fs::read(root.join("old-resource")).unwrap(), b"old");
}

#[test]
fn tarball_extracts_only_the_named_file_and_verifies_the_executable() {
    let tmp = tempfile::tempdir().unwrap();
    let target = installation(tmp.path(), OLD);
    let member = "notes-linux/notes";
    let tarball = |content: &[u8]| {
        let gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut tar = tar::Builder::new(gzip);
        for (name, bytes) in [
            ("notes-linux/LICENSE", b"license".as_slice()),
            (member, content),
        ] {
            let mut header = tar::Header::new_gnu();
            header.set_size(bytes.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            tar.append_data(&mut header, name, bytes).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap()
    };
    let offer = |content: &[u8]| {
        packed("notes.tar.gz", &tarball(content), member)
            .updater()
            .check()
            .unwrap()
            .unwrap()
    };
    assert!(matches!(
        offer(b"wrong").stage(&target),
        Err(Error::Integrity { .. })
    ));
    offer(NEW)
        .stage(&target)
        .unwrap()
        .install(|| Ok(()))
        .unwrap()
        .confirm()
        .unwrap();
    assert_eq!(fs::read(tmp.path().join("notes.exe")).unwrap(), NEW);
    assert!(!tmp.path().join("LICENSE").exists());
}

#[test]
fn archive_member_must_not_escape_the_staging_directory() {
    for name in [
        "/notes",
        "../notes",
        "notes//a",
        "C:\\notes",
        "notes/./app",
        "notes/.. /file",
        "notes/NUL.txt",
        "notes/log:extra",
        "notes/COM1",
        "notes/foo.",
    ] {
        let feed = packed("notes.zip", &bundle(false), name);
        assert!(matches!(
            feed.updater().check(),
            Err(Error::Manifest { .. })
        ));
    }
}
