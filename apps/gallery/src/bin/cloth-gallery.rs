use gallery::cloth::Deck;
use plico::prelude::*;
use plico_desktop::{NativeApp, PreviewScenario, WindowOptions};
use snafu::{ResultExt, Snafu};
use std::path::PathBuf;

const BLACK: u32 = 0x000000;

#[derive(Default)]
struct ClothGallery {
    deck: Deck,
    customize: bool,
    muted_reflections: bool,
}

impl plico_dev::App for ClothGallery {
    fn theme(&self) -> Theme {
        Theme {
            surface: BLACK,
            panel: 0x17171b,
            control: 0x27272c,
            foreground: 0xf5f5f7,
            muted: 0x9e9ea6,
            ..Theme::dark()
        }
    }

    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        let [width, height] = cx.viewport_size();
        let width_ratio = if width >= 600. { 0.34 } else { 0.60 };
        let card_width = (width * width_ratio)
            .min((height - 250.) * 0.70 / 1.32)
            .clamp(120., 380.);
        let band = card_width / 0.70 * 1.32;
        let button_size = if width >= 600. { 56. } else { 52. };
        let action_width = (width - 48.).min(if width >= 600. { 372. } else { 312. });
        let material = LiquidGlass {
            tint: Color::Literal(0x2a2932),
            tint_opacity: 0.7,
            rim: if self.muted_reflections { 0.32 } else { 1. },
            fallback: Color::Literal(0x29282e),
            ..LiquidGlass::reflection()
        };
        column(cx)
            .width_percent(100.)
            .height_percent(100.)
            .background(Color::Literal(BLACK))
            .align(Align::Center)
            .justify(Justify::Center)
            .gap(12)
            .children(|cx| {
                self.deck.show(cx, width, band, card_width, BLACK);
                row(cx)
                    .height(button_size)
                    .width(action_width)
                    .gap(12)
                    .align(Align::Center)
                    .children(|cx| {
                        if button(cx)
                            .text("Customise")
                            .grow(1.)
                            .height(button_size)
                            .font_size(17)
                            .weight(550)
                            .radius(button_size * 0.5)
                            .color(Color::Literal(0xffffff))
                            .material(material)
                            .clicked()
                        {
                            self.customize = !self.customize;
                        }
                        if button(cx)
                            .aria_label("Add sample photo")
                            .text("+")
                            .width(button_size)
                            .height(button_size)
                            .padding_x(0)
                            .padding_y(0)
                            .font_size(25)
                            .weight(450)
                            .radius(button_size * 0.5)
                            .color(Color::Literal(0xffffff))
                            .disabled(!self.deck.can_add())
                            .material(material)
                            .clicked()
                        {
                            self.deck.add();
                            cx.request_animation_frame();
                        }
                    });
                if self.customize {
                    column(cx)
                        .absolute((width - action_width) / 2., 24.)
                        .width(action_width)
                        .padding(16)
                        .radius(18.)
                        .background(Color::Panel)
                        .border(1., Color::Border)
                        .children(|cx| {
                            switch(cx, "Soft reflections", &mut self.muted_reflections);
                        });
                }
            });
    }
}

#[derive(usage_rs::Cli)]
#[usage(bin = "cloth-gallery", about = "A swipeable cloth-photo gallery")]
struct Options {
    /// Read a deterministic preview scenario.
    #[usage(long)]
    scenario: Option<PathBuf>,
    /// Save a standalone gallery screenshot.
    #[usage(long)]
    capture: Option<PathBuf>,
}

#[derive(Debug, Snafu)]
enum Error {
    #[snafu(display("Could not open Cloth Gallery: {source}"))]
    Window { source: plico_desktop::DesktopError },
    #[snafu(display("Could not render Cloth Gallery: {source}"))]
    Render { source: plico_desktop::PreviewError },
    #[snafu(display("Could not save the screenshot: {source}"))]
    Capture { source: plico_desktop::CaptureError },
}

fn main() -> Result<(), Error> {
    let options = Options::parse();
    if let Some(output) = options.capture {
        let scenario = if let Some(path) = options.scenario {
            PreviewScenario::<()>::load(path).context(RenderSnafu)?
        } else {
            PreviewScenario {
                viewport: plico_desktop::PreviewViewport {
                    width: 900,
                    height: 900,
                    scale: 1.,
                },
                ..Default::default()
            }
        };
        return scenario
            .render(|()| NativeApp(ClothGallery::default()))
            .context(RenderSnafu)?
            .write_png(output)
            .context(CaptureSnafu);
    }
    plico_desktop::run(
        ClothGallery::default(),
        WindowOptions::new()
            .title("Cloth Gallery")
            .initial_inner_size(900, 900)
            .min_inner_size(340, 535),
    )
    .context(WindowSnafu)
}
