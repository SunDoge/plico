use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_foundation::NSString;
use objc2_ui_kit::*;
use plico_renderer::{
    FrameSource,
    platform::{
        EffectCompletion, EffectErrorCode, EffectPayload, EffectResult, effect::HapticFeedback,
    },
};

fn play(feedback: HapticFeedback) {
    use HapticFeedback::*;
    let mtm = MainThreadMarker::new().expect("UIKit main thread");
    match feedback {
        Selection => UISelectionFeedbackGenerator::new(mtm).selectionChanged(),
        Light | Medium | Heavy => {
            let style = match feedback {
                Light => UIImpactFeedbackStyle::Light,
                Heavy => UIImpactFeedbackStyle::Heavy,
                _ => UIImpactFeedbackStyle::Medium,
            };
            // The view-based initializer requires iOS 17.5.
            #[allow(deprecated)]
            UIImpactFeedbackGenerator::initWithStyle(UIImpactFeedbackGenerator::alloc(mtm), style)
                .impactOccurred();
        }
        Success | Warning | Error => {
            let kind = match feedback {
                Success => UINotificationFeedbackType::Success,
                Warning => UINotificationFeedbackType::Warning,
                _ => UINotificationFeedbackType::Error,
            };
            UINotificationFeedbackGenerator::new(mtm).notificationOccurred(kind);
        }
    }
}

pub(super) fn drain(source: &mut impl FrameSource) -> bool {
    let mut completed = false;
    while let Some(request) = source.take_effect() {
        let op = request.payload.op();
        let result = match request.payload {
            EffectPayload::Haptic { feedback } => {
                play(feedback);
                EffectResult::Unit
            }
            // SAFETY: the pasteboard operations are on the main thread, in
            // response to explicit clipboard requests from the application.
            EffectPayload::ClipboardRead => EffectResult::ClipboardText(
                unsafe { UIPasteboard::generalPasteboard().string() }.map(|s| s.to_string()),
            ),
            EffectPayload::ClipboardWrite { text } => {
                unsafe {
                    UIPasteboard::generalPasteboard().setString(Some(&NSString::from_str(&text)))
                };
                EffectResult::Unit
            }
            EffectPayload::AppDirsResolve(dirs) => EffectResult::AppDirectories(dirs),
            EffectPayload::Invalid { message, .. } => EffectResult::Error {
                code: EffectErrorCode::InvalidRequest,
                message,
            },
            _ => EffectResult::Error {
                code: EffectErrorCode::Unsupported,
                message: format!("iOS host does not implement {op:?}"),
            },
        };
        source.complete_effect(EffectCompletion {
            id: request.id,
            op,
            result,
        });
        completed = true;
    }
    completed
}
