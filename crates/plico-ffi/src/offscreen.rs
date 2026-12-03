use super::{decode, view::Node};
use plico_core::UiContext;
use plico_renderer::SemanticRole;
use plico_runtime::{HostView, testing::Tester};
use serde::Deserialize;

#[derive(Deserialize)]
struct Frame {
    view: Node,
    click: Option<String>,
    #[serde(default)]
    steps: Vec<Step>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Step {
    Click { label: String },
    ReplaceView { view: Node },
    Key { key: String },
}

struct ForeignView {
    root: Node,
    action: u32,
}

impl HostView for ForeignView {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        self.root.show(cx, &mut self.action);
    }
}

impl Frame {
    fn run(self) -> isize {
        if !self.view.valid()
            || self.click.is_some() && !self.steps.is_empty()
            || self
                .steps
                .iter()
                .any(|step| matches!(step, Step::ReplaceView { view } if !view.valid()))
        {
            return -1;
        }
        let source = ForeignView {
            root: self.view,
            action: 0,
        };
        let Ok(mut host) = Tester::new(source, 400, 240) else {
            return -2;
        };
        if let Some(label) = self.click {
            if host.click(&label).is_err() || host.view().action == 0 {
                return -2;
            }
            return isize::try_from(host.view().action).unwrap_or(-2);
        }
        if !self.steps.is_empty() {
            for step in self.steps {
                let result = match step {
                    Step::Click { label } => host.click(&label).map(|_| ()),
                    Step::ReplaceView { view } => host.update_view(|current| current.root = view),
                    Step::Key { key } => host.key(key).map(|_| ()),
                };
                if result.is_err() {
                    return -2;
                }
            }
            return isize::try_from(host.view().action).unwrap_or(-2);
        }
        host.scene_snapshot().map_or(-2, |scene| {
            isize::try_from(scene.commands.len()).unwrap_or(-2)
        })
    }
}

/// Render an offscreen frame or run a sequence against a single retained
/// source. Return the command count or most recent action ID, respectively.
/// Negative results distinguish invalid input, runtime failure, and panic.
///
/// # Safety
/// The input must be readable for `len` bytes throughout this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_frame(data: *const u8, len: usize) -> isize {
    std::panic::catch_unwind(|| unsafe { decode::<Frame>(data, len) }.map_or(-1, Frame::run))
        .unwrap_or(-3)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Measurement {
    view: Node,
    viewport: [u32; 2],
    targets: Vec<Target>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Target {
    role: String,
    label: String,
    occurrence: Option<usize>,
}

/// One rectangle in logical pixels, in left/top/right/bottom order.
#[repr(C)]
pub struct Rect {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

impl Measurement {
    fn rectangles(self) -> Result<Vec<Rect>, isize> {
        let [width, height] = self.viewport;
        if width == 0 || height == 0 || !self.view.valid() {
            return Err(-1);
        }
        let host = Tester::new(
            ForeignView {
                root: self.view,
                action: 0,
            },
            width,
            height,
        )
        .map_err(|_| -2_isize)?;
        self.targets
            .into_iter()
            .map(|target| {
                let role = SemanticRole::from_name(&target.role).ok_or(-1_isize)?;
                let node = host
                    .get_by_role_at(role, &target.label, target.occurrence)
                    .map_err(|_| -2_isize)?;
                let [left, top, right, bottom] = node.bounds;
                Ok(Rect {
                    left,
                    top,
                    right,
                    bottom,
                })
            })
            .collect()
    }
}

/// Lay out a view and return rectangles for semantic targets in request order.
///
/// # Safety
/// Input must be readable for `len` bytes. A non-null output must be writable
/// for `capacity` rectangles throughout the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_measure(
    data: *const u8,
    len: usize,
    output: *mut Rect,
    capacity: usize,
) -> isize {
    std::panic::catch_unwind(|| {
        let Some(request) = (unsafe { decode::<Measurement>(data, len) }) else {
            return -1;
        };
        let count = request.targets.len();
        if count > capacity || (count > 0 && output.is_null()) {
            return -4;
        }
        match request.rectangles() {
            Ok(rectangles) => {
                if count > 0 {
                    unsafe { std::ptr::copy_nonoverlapping(rectangles.as_ptr(), output, count) };
                }
                count as isize
            }
            Err(status) => status,
        }
    })
    .unwrap_or(-3)
}
