//! Deliver Activity callbacks on the native event loop. The Java UI thread never waits for a frame.
use super::AndroidApp;
use jni::{
    JavaVM, jni_sig, jni_str,
    objects::{JClass, JObject, JValue},
    refs::Global,
};
use std::{
    collections::HashMap,
    sync::{
        Arc, LazyLock, Mutex,
        atomic::{AtomicI64, Ordering},
        mpsc,
    },
};

pub(super) enum Event {
    Back,
    BackGesture(plico_renderer::BackGesture),
    SafeArea([u32; 4]),
    ReducedMotion(bool),
}

type Sink = (mpsc::Sender<Event>, Arc<dyn Fn() + Send + Sync>);
static SINKS: LazyLock<Mutex<HashMap<i64, Sink>>> = LazyLock::new(Default::default);
static NEXT: AtomicI64 = AtomicI64::new(1);

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_plico_PlicoActivity_reducedMotion(
    _: jni::EnvUnowned<'_>,
    _: JClass<'_>,
    token: i64,
    reduced: jni::sys::jboolean,
) {
    send(token, Event::ReducedMotion(reduced));
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_plico_PlicoActivity_requestBack(
    _: jni::EnvUnowned<'_>,
    _: JClass<'_>,
    token: i64,
) -> jni::sys::jboolean {
    send(token, Event::Back)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_plico_PlicoActivity_safeArea(
    _: jni::EnvUnowned<'_>,
    _: JClass<'_>,
    token: i64,
    top: i32,
    right: i32,
    bottom: i32,
    left: i32,
) {
    send(
        token,
        Event::SafeArea([top, right, bottom, left].map(|v| v.max(0) as u32)),
    );
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_plico_PlicoActivity_backGesture(
    _: jni::EnvUnowned<'_>,
    _: JClass<'_>,
    token: i64,
    phase: i32,
    progress: f32,
) {
    use plico_renderer::BackGesture;
    let event = match phase {
        0 => BackGesture::Started,
        1 => BackGesture::Progress(progress),
        2 => BackGesture::Cancelled,
        _ => return,
    };
    send(token, Event::BackGesture(event));
}

fn send(token: i64, event: Event) -> bool {
    let sinks = SINKS.lock().unwrap();
    if let Some((tx, wake)) = sinks.get(&token)
        && tx.send(event).is_ok()
    {
        wake();
        true
    } else {
        false
    }
}

pub(super) struct Events {
    token: i64,
    rx: mpsc::Receiver<Event>,
    pub owns_back: bool,
}

impl Events {
    pub fn install(app: &AndroidApp, wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        let token = NEXT.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel();
        SINKS.lock().unwrap().insert(token, (tx, wake));
        // Activities without the Java bridge can still receive the native Back key.
        let installed = optional_bridge(app, |env, activity| {
            env.call_method(
                activity,
                jni_str!("plicoInstallEvents"),
                jni_sig!((long)->void),
                &[JValue::Long(token)],
            )?;
            Ok(())
        });
        Self {
            token,
            rx,
            owns_back: installed && AndroidApp::sdk_version() >= 33,
        }
    }

    pub fn take(&self) -> Option<Event> {
        self.rx.try_recv().ok()
    }
}

impl Drop for Events {
    fn drop(&mut self) {
        SINKS.lock().unwrap().remove(&self.token);
    }
}

pub(super) fn background(app: &AndroidApp) {
    let _ = JavaVM::singleton().and_then(|vm| {
        vm.attach_current_thread(|env| {
            let raw = app.activity_as_ptr().cast();
            // SAFETY: AndroidApp owns this Activity reference throughout the call.
            let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
            env.call_method(
                activity,
                jni_str!("moveTaskToBack"),
                jni_sig!((boolean)->boolean),
                &[JValue::Bool(true)],
            )?;
            Ok(())
        })
    });
}

pub(super) fn system_bar_icons(app: &AndroidApp, dark: bool) {
    optional_bridge(app, |env, activity| {
        env.call_method(
            activity,
            jni_str!("plicoSystemBarIcons"),
            jni_sig!((boolean)->void),
            &[JValue::Bool(dark)],
        )?;
        Ok(())
    });
}

fn optional_bridge(
    app: &AndroidApp,
    call: impl FnOnce(&mut jni::Env<'_>, &JObject<'_>) -> jni::errors::Result<()>,
) -> bool {
    JavaVM::singleton()
        .and_then(|vm| {
            vm.attach_current_thread(|env| {
                let raw = app.activity_as_ptr().cast();
                // SAFETY: AndroidApp owns this Activity reference throughout the call.
                let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
                let result = call(env, activity.as_ref());
                if result.is_err() && env.exception_check() {
                    env.exception_clear();
                }
                result
            })
        })
        .is_ok()
}
