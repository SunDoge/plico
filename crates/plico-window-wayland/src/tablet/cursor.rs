use super::*;
use plico::CursorStyle;
use sctk::seat::pointer::CursorIcon;
use sctk::shm::Shm;

pub(crate) struct CursorHost<'a> {
    pub conn: &'a Connection,
    pub queue: &'a Queue,
    pub compositor: &'a CompositorState,
    pub shm: &'a Shm,
    pub scale: f64,
}

impl Tablet {
    pub fn cursor_deadline(&self) -> Option<Instant> {
        self.tools
            .values()
            .filter_map(|pen| pen.cursor_animation.as_ref().map(|a| a.deadline))
            .min()
    }

    pub fn animate_cursors(&mut self, now: Instant) {
        for (tool, pen) in &mut self.tools {
            if let (Some(surface), Some((_, scale))) = (&pen.cursor_surface, pen.cursor)
                && let Some(image) = pen.cursor_animation.as_mut().and_then(|a| a.advance(now))
            {
                let (x, y) = crate::cursor::attach_image(surface, image, scale);
                tool.set_cursor(pen.enter_serial, Some(surface), x, y);
            }
        }
    }
}

impl Pen {
    pub(super) fn update_cursor(
        &mut self,
        tool: &Tool,
        style: CursorStyle,
        host: &CursorHost<'_>,
        themes: &mut crate::cursor::Images,
    ) {
        let scale = match (self.device.is_some(), style) {
            (false, style) if style != CursorStyle::Hidden => {
                host.scale.ceil().clamp(1., 8.) as u32
            }
            _ => 1,
        };
        if self.cursor == Some((style, scale)) {
            return;
        }
        self.cursor = Some((style, scale));
        self.cursor_animation = None;
        if style == CursorStyle::Hidden {
            tool.set_cursor(self.enter_serial, None, 0, 0);
        } else if let Some(device) = &self.device {
            if let Some(shape) = input::cursor_for!(style, Shape) {
                device.set_shape(self.enter_serial, shape);
            }
        } else {
            let Some(icon) = input::cursor_for!(style, CursorIcon) else {
                return;
            };
            let image = themes.get(host.conn, host.shm, icon, scale);
            let surface = self
                .cursor_surface
                .get_or_insert_with(|| host.compositor.create_surface(host.queue));
            let Some(image) = image else {
                if crate::cursor::ensure_arrow(
                    surface,
                    host.shm,
                    scale as i32,
                    &mut self.fallback_cursor_scale,
                ) {
                    let (x, y) = crate::cursor::ARROW_HOTSPOT;
                    tool.set_cursor(self.enter_serial, Some(surface), x, y);
                }
                return;
            };
            self.fallback_cursor_scale = None;
            self.cursor_animation = image.animation;
            let (x, y) = crate::cursor::attach_image(surface, &image.first, scale);
            tool.set_cursor(self.enter_serial, Some(surface), x, y);
        }
    }
}
