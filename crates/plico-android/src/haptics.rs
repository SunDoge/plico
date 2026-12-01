//! Dispatch to the Activity's UI thread; the Android View honors system settings.
use super::AndroidApp;
use jni::{
    JavaVM, jni_sig, jni_str,
    objects::{JObject, JValue},
    refs::Global,
};
use plico_renderer::platform::effect::HapticFeedback;

pub(super) fn play(app: &AndroidApp, feedback: HapticFeedback) -> jni::errors::Result<()> {
    JavaVM::singleton()?.attach_current_thread(|env| {
        let raw = app.activity_as_ptr().cast();
        // SAFETY: AndroidApp keeps this borrowed global Activity reference alive.
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        let kind = env.new_string(match feedback {
            HapticFeedback::Selection => "selection",
            HapticFeedback::Light => "light",
            HapticFeedback::Medium => "medium",
            HapticFeedback::Heavy => "heavy",
            HapticFeedback::Success => "success",
            HapticFeedback::Warning => "warning",
            HapticFeedback::Error => "error",
        })?;
        env.call_method(
            activity,
            jni_str!("plicoHaptic"),
            jni_sig!((java.lang.String) -> void),
            &[JValue::Object(&kind)],
        )?;
        Ok(())
    })
}
