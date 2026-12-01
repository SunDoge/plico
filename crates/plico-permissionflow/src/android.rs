//! Android host binding. `plico_android::run` installs the live Activity.
use super::{Cancellation, Error, Permission, Status};
use android_activity::AndroidApp;
use jni::{
    Env, JavaVM, jni_sig, jni_str,
    objects::{JObject, JValue},
    refs::Global,
};
use std::{
    sync::{Arc, Mutex, Weak},
    time::Duration,
};

static CURRENT: Mutex<Weak<AndroidApp>> = Mutex::new(Weak::new());

/// Keep the Activity attached to this native event loop.
pub struct Binding(Arc<AndroidApp>);
pub fn install(activity: AndroidApp) -> Binding {
    let app = Arc::new(activity);
    *CURRENT.lock().unwrap() = Arc::downgrade(&app);
    Binding(app)
}
impl Drop for Binding {
    fn drop(&mut self) {
        let mut current = CURRENT.lock().unwrap();
        if current.ptr_eq(&Arc::downgrade(&self.0)) {
            *current = Weak::new();
        }
    }
}

fn activity<T>(
    run: impl for<'local> FnOnce(&mut Env<'local>, &JObject) -> jni::errors::Result<T>,
) -> Result<T, Error> {
    let app = CURRENT
        .lock()
        .unwrap()
        .upgrade()
        .ok_or(Error::ActivityUnavailable)?;
    JavaVM::singleton()
        .and_then(|vm| {
            vm.attach_current_thread(|env| {
                let raw = app.activity_as_ptr().cast();
                // AndroidApp retains its Activity until this attached call returns.
                let object = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
                run(env, object.as_ref())
            })
        })
        .map_err(|_| Error::System)
}

fn status(permission: Permission, code: i32) -> Result<Status, Error> {
    match code {
        0 => Ok(Status::Unknown),
        1 => Ok(Status::NotDetermined),
        2 => Ok(Status::Denied),
        3 => Ok(Status::Granted),
        -2 => Err(Error::Unsupported),
        -3 => Err(Error::MissingDeclaration { permission }),
        -4 => Err(Error::ActivityUnavailable),
        _ => Err(Error::System),
    }
}

pub(crate) fn check(p: Permission) -> Result<Status, Error> {
    status(
        p,
        activity(|env, app| {
            let key = env.new_string(p.id())?;
            env.call_method(
                app,
                jni_str!("plicoCheckPermission"),
                jni_sig!((java.lang.String)->int),
                &[JValue::Object(&key)],
            )?
            .i()
        })?,
    )
}

pub(crate) fn request(p: Permission, cancel: &Cancellation) -> Result<Status, Error> {
    let before = check(p)?;
    cancel.pause(Duration::ZERO, before)?;
    let call = activity(|env, app| {
        let key = env.new_string(p.id())?;
        let call = env
            .call_method(
                app,
                jni_str!("plicoRequestPermission"),
                jni_sig!("(Ljava/lang/String;)Ldev/plico/PlicoPermissions$Call;"),
                &[JValue::Object(&key)],
            )?
            .l()?;
        env.new_global_ref(call)
    })?;
    let vm = JavaVM::singleton().map_err(|_| Error::System)?;
    loop {
        let code = vm
            .attach_current_thread(|env| {
                env.call_method(
                    &call,
                    jni_str!("awaitResult"),
                    jni_sig!((long)->int),
                    &[JValue::Long(100)],
                )?
                .i()
            })
            .map_err(|_| Error::System)?;
        if code != -1 {
            return status(p, code);
        }
        if let Err(error) = cancel.pause(Duration::ZERO, before) {
            let _ = vm.attach_current_thread(|env| {
                env.call_method(&call, jni_str!("cancel"), jni_sig!(() -> void), &[])?
                    .v()
            });
            return Err(error);
        }
    }
}

pub(crate) fn open_settings(permission: Permission) -> Result<(), Error> {
    let code = activity(|env, app| {
        env.call_method(
            app,
            jni_str!("plicoOpenPermissionSettings"),
            jni_sig!(() -> int),
            &[],
        )?
        .i()
    })?;
    status(permission, code).map(|_| ())
}
