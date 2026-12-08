//! Capture common Gallery states through the same tree as the desktop window.
use gallery::{Page, retained_gallery::RetainedGallery};
use plico_desktop::testing::Command;
use plico_desktop::{CaptureError, PreviewError, PreviewScenario, PreviewStep, PreviewViewport};
use snafu::{ResultExt, Snafu};
use std::path::PathBuf;

#[derive(usage_rs::Cli)]
#[usage(
    bin = "gallery-capture",
    about = "Capture gallery pages for visual verification"
)]
struct Options {
    #[usage(long)]
    out: PathBuf,
    #[usage(long, default = "1120")]
    width: u32,
    #[usage(long, default = "820")]
    height: u32,
    #[usage(long)]
    dark: bool,
    #[usage(long)]
    large: bool,
    #[usage(long, default = "workspace")]
    page: String,
    #[usage(long)]
    game_sample: bool,
    #[usage(long)]
    markdown_complete: bool,
    #[usage(long, default = "1000")]
    game_ms: u64,
    #[usage(long)]
    game_move: bool,
    #[usage(long)]
    expanded: bool,
    #[usage(long)]
    compact: bool,
    #[usage(long)]
    empty: bool,
    #[usage(long)]
    dirty: bool,
    #[usage(long)]
    modal: bool,
    #[usage(long)]
    popover: bool,
    #[usage(long)]
    select: bool,
    #[usage(long)]
    menu: bool,
    #[usage(long)]
    tooltip: bool,
    /// Image format for the network image page: webp or gif.
    #[usage(long, default = "webp")]
    image_format: String,
    /// Image playback position in milliseconds.
    #[usage(long, default = "0")]
    image_ms: u64,
    /// Render the Glass page with backdrop blur disabled, for diffing.
    #[usage(long)]
    glass_off: bool,
}
#[derive(Debug, Snafu)]
enum Error {
    #[snafu(display("capture IO failed: {source}"))]
    Io { source: std::io::Error },
    #[snafu(display("capture failed: {source}"))]
    Render { source: PreviewError },
    #[snafu(display("could not write the PNG: {source}"))]
    Png { source: CaptureError },
    #[snafu(display("{message}"))]
    Input { message: String },
}
fn run() -> Result<(), Error> {
    let options = Options::parse();
    snafu::ensure!(
        (1..=8192).contains(&options.width) && (1..=8192).contains(&options.height),
        InputSnafu {
            message: "dimensions must be between 1 and 8192"
        }
    );
    let page = match options.page.as_str() {
        "workspace" => Page::Workspace,
        "layout" => Page::Layout,
        "controls" => Page::Controls,
        "motion" => Page::Motion,
        "lists" => Page::Lists,
        "charts" => Page::Charts,
        "2048" => Page::Game2048,
        "mines" => Page::Mines,
        "markdown" => Page::Markdown,
        "glass" => Page::Glass,
        "calendar" => Page::Calendar,
        "images" => Page::Images,
        "effects" => Page::Effects,
        _ => {
            return Err(Error::Input {
                message:
                    "page must be workspace, layout, controls, motion, lists, charts, 2048, mines, markdown, glass, calendar, images or effects"
                        .into(),
            });
        }
    };
    if let Some(parent) = options.out.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).context(IoSnafu)?;
    }
    let mut app = RetainedGallery::default();
    app.shell.navigation.go(page);
    app.shell.dark = options.dark;
    app.shell.large = options.large;
    app.shell.navigation.compact = options.compact;
    let mut scenario = PreviewScenario::<()> {
        viewport: PreviewViewport {
            width: options.width,
            height: options.height,
            scale: 1.,
        },
        time_ms: if page == Page::Images {
            options.image_ms
        } else {
            options.game_ms
        },
        ..PreviewScenario::default()
    };
    if page == Page::Images {
        use gallery::images::Format;
        let format = match options.image_format.as_str() {
            "webp" => Format::WebP,
            "gif" => Format::Gif,
            _ => {
                return Err(Error::Input {
                    message: "image-format must be webp or gif".into(),
                });
            }
        };
        app.images()
            .load_for_capture(format)
            .map_err(|message| Error::Input { message })?;
    }
    if options.markdown_complete {
        app.markdown_chat.burst();
        app.markdown_chat.stream.reduced_motion = true;
        app.markdown_chat.follow = false;
    }
    if options.game_sample {
        app.game2048 = gallery::game2048::Game::from_cells([
            [2, 2, 4, 8],
            [4, 8, 16, 32],
            [8, 16, 64, 128],
            [0, 0, 256, 512],
        ]);
        app.game2048.score = 2948;
        app.game2048.best = 8192;
    }
    if options.game_move {
        app.game2048.move_dir(gallery::game2048::Direction::Left);
    }
    if options.empty {
        for project in &mut app.workspace.projects {
            project.archived = true;
        }
        app.workspace.selected = 0;
    }
    if options.dirty {
        app.workspace.projects[0].draft.autosave = true;
    }
    let mut click = |role: &str, label: &str| {
        scenario.steps.push(PreviewStep {
            after_ms: 0,
            command: Command::Click {
                role: role.into(),
                label: label.into(),
                occurrence: None,
            },
        });
    };
    if options.expanded {
        match page {
            Page::Motion => click("button", "Animate layout"),
            Page::Controls => click("button", "Channel details"),
            _ => {}
        }
    }
    if options.modal {
        click("button", "Edit preferences");
    }
    if options.popover {
        click(
            "button",
            if page == Page::Calendar {
                "Pick a date"
            } else {
                "Quick settings"
            },
        );
    }
    if options.select {
        click("combobox", "Channel");
    }
    if options.menu {
        if !options.popover {
            click("button", "Quick settings");
        }
        click("button", "Actions");
    }
    if options.tooltip {
        scenario.steps.push(PreviewStep {
            after_ms: 0,
            command: Command::Focus {
                role: "button".into(),
                label: "Increment".into(),
                occurrence: None,
            },
        });
    }
    if options.glass_off {
        app.set_glass_enabled(false);
    }
    scenario
        .render_tree(|()| app)
        .context(RenderSnafu)?
        .write_png(&options.out)
        .context(PngSnafu)?;
    println!("wrote {}", options.out.display());
    Ok(())
}
fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}
