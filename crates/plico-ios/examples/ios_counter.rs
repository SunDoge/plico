#[cfg(target_os = "ios")]
use plico_tree::prelude::*;

#[cfg(target_os = "ios")]
#[derive(Default)]
struct Counter {
    count: u32,
    name: String,
    effects: plico_renderer::platform::EffectQueue,
}
#[cfg(target_os = "ios")]
impl TreeView for Counter {
    fn take_effect(&mut self) -> Option<plico_renderer::EffectRequest> {
        self.effects.pop()
    }

    fn on_unhandled_key(&mut self, key: &plico_renderer::KeyEvent, _: std::time::Duration) -> bool {
        if key.phase == plico_renderer::KeyPhase::Down && key.key == "BrowserBack" {
            self.name.clear();
            true
        } else {
            false
        }
    }

    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column()
            .size_full()
            .align(Align::Center)
            .justify(Justify::Center)
            .gap(20.)
            .show(ui, |ui| {
                column()
                    .absolute(0., 64.)
                    .width_full()
                    .align(Align::Center)
                    .show(ui, |ui| {
                        text_input("Name", &mut self.name)
                            .placeholder("Name")
                            .width(220.)
                            .show(ui);
                    });
                text(if self.name.is_empty() {
                    "Plico"
                } else {
                    self.name.as_str()
                })
                .font_size(32.)
                .show(ui);
                fmt!("Count  {}", self.count).font_size(24.).show(ui);
                if button("Increment")
                    .primary()
                    .width(220.)
                    .height(60.)
                    .show(ui)
                    .clicked()
                {
                    self.count += 1;
                    self.effects
                        .push(plico_renderer::platform::EffectPayload::Haptic {
                            feedback: plico_renderer::platform::effect::HapticFeedback::Selection,
                        });
                }
                if button("Reset").width(220.).height(48.).show(ui).clicked() {
                    self.count = 0;
                }
            });
    }
}

#[cfg(target_os = "ios")]
fn main() {
    let font = include_bytes!("../../../backend/examples/web-preview/public/DejaVuSans.ttf");
    plico_ios::run(Counter::default(), font).expect("iOS event loop");
}

#[cfg(not(target_os = "ios"))]
fn main() {
    eprintln!("Build this example for iOS. See crates/plico-ios/README.md.");
}
