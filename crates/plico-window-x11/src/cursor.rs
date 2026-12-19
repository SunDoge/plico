//! Cache themed server cursors for the lifetime of the XCB connection.
//! Edge cursors temporarily override the content cursor, as in MyGO window.go.
use super::*;
use plico_renderer::{WindowResizeEdges as Edge, style::CursorStyle};
use x11rb::{cursor::Handle, resource_manager};

pub(super) struct Cursors {
    theme: Option<Handle>,
    loaded: HashMap<&'static str, Cursor>,
}

impl Cursors {
    pub fn new(c: &XCBConnection, screen: usize, db: &resource_manager::Database) -> Self {
        let theme = Handle::new(c, screen, db)
            .ok()
            .and_then(|cookie| cookie.reply().ok());
        Self {
            theme,
            loaded: HashMap::new(),
        }
    }

    fn load(&mut self, c: &XCBConnection, name: &'static str, fallback: &'static str) -> Cursor {
        *self.loaded.entry(name).or_insert_with(|| {
            if name == "hidden" {
                return invisible(c).unwrap_or(0);
            }
            self.theme
                .as_ref()
                .and_then(|h| {
                    h.load_cursor(c, name)
                        .or_else(|_| h.load_cursor(c, fallback))
                        .ok()
                })
                .unwrap_or(0)
        })
    }

    pub fn sync(&mut self, w: &mut Client, style: CursorStyle) {
        let icon = if let Some(edge) = w.edge {
            let name = [
                "nw-resize",
                "n-resize",
                "ne-resize",
                "e-resize",
                "se-resize",
                "s-resize",
                "sw-resize",
                "w-resize",
            ][edge as usize];
            (name, "crosshair")
        } else {
            use CursorStyle::*;
            match style {
                Default => ("default", "left_ptr"),
                Pointer => ("pointer", "hand2"),
                Text => ("text", "xterm"),
                Crosshair => ("crosshair", "cross"),
                Move => ("move", "fleur"),
                Wait => ("wait", "watch"),
                NotAllowed => ("not-allowed", "crossed_circle"),
                EwResize => ("ew-resize", "sb_h_double_arrow"),
                NsResize => ("ns-resize", "sb_v_double_arrow"),
                Grab => ("grab", "hand1"),
                Grabbing => ("grabbing", "hand2"),
                Hidden => ("hidden", ""),
            }
        };
        if w.cursor == Some(icon.0) {
            return;
        }
        let c = w.surface.conn.as_ref();
        let cursor = self.load(c, icon.0, icon.1);
        let _ = c.change_window_attributes(
            w.surface.id.get(),
            &ChangeWindowAttributesAux::new().cursor(cursor),
        );
        w.cursor = Some(icon.0);
    }
}

fn invisible(c: &XCBConnection) -> Option<Cursor> {
    let pix = c.generate_id().ok()?;
    let gc = c.generate_id().ok()?;
    let id = c.generate_id().ok()?;
    c.create_pixmap(1, pix, c.setup().roots.first()?.root, 1, 1)
        .ok()?;
    c.create_gc(gc, pix, &CreateGCAux::new().foreground(0))
        .ok()?;
    c.poly_fill_rectangle(
        pix,
        gc,
        &[Rectangle {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        }],
    )
    .ok()?;
    c.create_cursor(id, pix, pix, 0, 0, 0, 0, 0, 0, 0, 0).ok()?;
    c.free_gc(gc).ok()?;
    c.free_pixmap(pix).ok()?;
    Some(id)
}

impl Client {
    pub fn resize_edge(&self, x: i16, y: i16) -> Option<u32> {
        if self.popup || self.opts.decorations || self.metrics.maximized || self.metrics.fullscreen
        {
            return None;
        }
        let edges = self.opts.effective_resize_edges();
        let border = self.surface.pixels(5) as i32;
        let x = i32::from(x);
        let y = i32::from(y);
        let left = x < border && edges.contains(Edge::LEFT);
        let top = y < border && edges.contains(Edge::TOP);
        let right = x >= self.metrics.physical_width as i32 - border && edges.contains(Edge::RIGHT);
        let bottom =
            y >= self.metrics.physical_height as i32 - border && edges.contains(Edge::BOTTOM);
        match (left, top, right, bottom) {
            (true, true, _, _) => Some(0),
            (_, true, true, _) => Some(2),
            (_, _, true, true) => Some(4),
            (true, _, _, true) => Some(6),
            (_, true, _, _) => Some(1),
            (_, _, true, _) => Some(3),
            (_, _, _, true) => Some(5),
            (true, _, _, _) => Some(7),
            _ => None,
        }
    }

    pub fn moveresize(&mut self, root: Window, atom: Atom, direction: u32) {
        let c = self.surface.conn.as_ref();
        let [x, y] = self.pointer;
        let id = self.surface.id.get();
        let _ = c.ungrab_pointer(0u32);
        let msg = ClientMessageEvent::new(32, id, atom, [x as u32, y as u32, direction, 1, 1]);
        let _ = c.send_event(
            false,
            root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            msg,
        );
        self.buttons = 0;
    }
}
