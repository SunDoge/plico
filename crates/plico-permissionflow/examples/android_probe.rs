//! Device fixture driven by scripts/test-android-permissions.sh.
#![cfg(target_os = "android")]

use android_activity::{AndroidApp, MainEvent, PollEvent};
use plico_permissionflow::{
    Cancellation, Error, Permission::*, Status, check, open_settings, request, request_with_cancel,
};
use std::path::PathBuf;

fn probe(directory: PathBuf) -> Result<(), String> {
    use std::fs;
    let report = |message: &str| fs::write(directory.join("permission-phase"), message).unwrap();
    let run = || -> Result<(), String> {
        let expect = |result: Result<Status, Error>, expected: Status| match result {
            Ok(status) if status == expected => Ok(()),
            other => Err(format!("expected {expected:?}, got {other:?}")),
        };
        expect(check(Camera), Status::NotDetermined)?;
        if !matches!(
            request(Microphone),
            Err(Error::MissingDeclaration {
                permission: Microphone
            })
        ) {
            return Err("undeclared microphone".into());
        }
        if !matches!(check(Accessibility), Err(Error::Unsupported)) {
            return Err("unsupported accessibility".into());
        }
        let cancel = Cancellation::default();
        cancel.cancel();
        if !matches!(
            request_with_cancel(Camera, &cancel),
            Err(Error::Cancelled { .. })
        ) {
            return Err("pre-cancelled camera".into());
        }
        if directory.join("close-mode").exists() {
            report("close-pending");
            let result = request_with_cancel(
                Camera,
                &Cancellation::default().with_timeout(std::time::Duration::from_secs(15)),
            );
            return match result {
                Err(Error::ActivityUnavailable) => Ok(()),
                other => Err(format!(
                    "pending request after Activity destruction: {other:?}"
                )),
            };
        }
        report("deny");
        expect(request(Camera), Status::Denied)?;
        expect(check(Camera), Status::Denied)?;
        report("allow");
        expect(request(Camera), Status::Granted)?;
        expect(request(Camera), Status::Granted)?;
        expect(check(Camera), Status::Granted)?;
        open_settings(Camera).map_err(|error| error.to_string())?;
        Ok(())
    };
    let outcome = run();
    report(&match &outcome {
        Ok(()) => "pass".into(),
        Err(error) => format!("fail {error}"),
    });
    outcome
}

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    let _binding = plico_permissionflow::android::install(app.clone());
    let mut directory = app.internal_data_path();
    let mut destroyed = false;
    let mut worker = None;
    while !destroyed {
        app.poll_events(None, |event| match event {
            PollEvent::Main(MainEvent::Resume { .. }) => {
                if let Some(dir) = directory.take() {
                    std::fs::create_dir_all(&dir).unwrap();
                    worker = Some(std::thread::spawn(move || {
                        let _ = probe(dir);
                    }));
                }
            }
            PollEvent::Main(MainEvent::Destroy) => destroyed = true,
            _ => {}
        });
    }
    if let Some(worker) = worker {
        worker.join().unwrap();
    }
}
