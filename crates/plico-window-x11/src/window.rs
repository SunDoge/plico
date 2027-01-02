//! ICCCM hints and EWMH requests follow the division used by MyGO internal/linux/x11.go.
use super::*;
use plico_renderer::{WindowInputMode, platform::WindowLevel};
use x11rb::{properties::WmSizeHints, protocol::shape};
x11rb::atom_manager! {
    pub Atoms:AtomCookies {
        XdndAware, XdndEnter, XdndLeave, XdndPosition, XdndStatus, XdndDrop, XdndFinished,
        XdndTypeList, XdndSelection, XdndActionCopy, XdndActionMove, XdndActionLink, XdndActionList,
        TARGETS, INCR, _PLICO_DROP, WM_PROTOCOLS,WM_DELETE_WINDOW,WM_CHANGE_STATE,UTF8_STRING,
        _NET_WM_NAME,_NET_WM_ICON,_NET_WM_PID,_MOTIF_WM_HINTS,_NET_WM_STATE,_NET_ACTIVE_WINDOW,
        _NET_WM_STATE_MAXIMIZED_VERT,_NET_WM_STATE_MAXIMIZED_HORZ,_NET_WM_STATE_FULLSCREEN,
        _NET_WM_STATE_MODAL,_NET_WM_WINDOW_TYPE_DIALOG,_NET_WM_STATE_DEMANDS_ATTENTION,_NET_WM_STATE_ABOVE,_NET_WM_STATE_BELOW,_NET_WM_MOVERESIZE,_NET_WM_WINDOW_TYPE,_NET_WM_WINDOW_TYPE_POPUP_MENU,
    }
}
impl X11Loop {
    pub fn create(
        &mut self,
        key: Key,
        options: WindowOptions,
        popup: Option<(Key, [i32; 2], bool)>,
        modal: Option<Window>,
    ) -> Result<(), Whatever> {
        if self.windows.contains_key(&key) {
            snafu::whatever!("Duplicate X11 window key");
        }
        let opts = options.normalized();
        let screen = self.screen();
        let c = self.conn.as_ref();
        let a = &self.atoms;
        let scale = self.scale;
        let px = |n: u32| (f64::from(n) * scale).round().clamp(1., 65535.) as u16;
        let (width, height) = opts.initial_inner_size;
        let (w, h) = (px(width), px(height));
        let fit = |x: i32, y: i32| {
            (
                x.clamp(0, i32::from(screen.width_in_pixels.saturating_sub(w))) as i16,
                y.clamp(0, i32::from(screen.height_in_pixels.saturating_sub(h))) as i16,
            )
        };
        let (x, y) = if let Some((owner, [dx, dy], rtl)) = popup {
            let Some(parent) = self.windows.get(&owner) else {
                snafu::whatever!("Missing X11 popup parent")
            };
            let at = c
                .translate_coordinates(parent.surface.id.get(), screen.root, 0, 0)
                .whatever_context("Locate popup parent")?
                .reply()
                .whatever_context("Read popup origin")?;
            let x = i32::from(at.dst_x) + (f64::from(dx) * scale).round() as i32;
            let y = i32::from(at.dst_y) + (f64::from(dy) * scale).round() as i32;
            fit(
                if rtl { x - i32::from(w) } else { x },
                if y + i32::from(h) > screen.height_in_pixels.into() {
                    y - i32::from(h)
                } else {
                    y
                },
            )
        } else if let Some((x, y)) = opts.initial_position {
            fit((x as f64 * scale) as i32, (y as f64 * scale) as i32)
        } else if opts.centered {
            (
                (screen.width_in_pixels.saturating_sub(w) / 2) as i16,
                (screen.height_in_pixels.saturating_sub(h) / 2) as i16,
            )
        } else {
            (0, 0)
        };
        let mut aux = CreateWindowAux::new()
            .border_pixel(0)
            .background_pixel(0)
            .override_redirect(u32::from(popup.is_some()))
            .event_mask(
                EventMask::EXPOSURE
                    | EventMask::VISIBILITY_CHANGE
                    | EventMask::STRUCTURE_NOTIFY
                    | EventMask::FOCUS_CHANGE
                    | EventMask::KEY_PRESS
                    | EventMask::KEY_RELEASE
                    | EventMask::POINTER_MOTION
                    | EventMask::BUTTON_PRESS
                    | EventMask::BUTTON_RELEASE
                    | EventMask::ENTER_WINDOW
                    | EventMask::LEAVE_WINDOW
                    | EventMask::PROPERTY_CHANGE,
            );
        let (depth, visual, colormap) = if (opts.background.requires_alpha() || opts.linux_csd)
            && let Some(v) = screen
                .allowed_depths
                .iter()
                .find(|d| d.depth == 32)
                .and_then(|d| {
                    d.visuals
                        .iter()
                        .find(|v| v.class == VisualClass::TRUE_COLOR)
                }) {
            let map = c.generate_id().whatever_context("Allocate colormap")?;
            c.create_colormap(ColormapAlloc::NONE, map, screen.root, v.visual_id)
                .whatever_context("Create alpha colormap")?;
            aux = aux.colormap(map);
            (32, v.visual_id, Some(map))
        } else {
            (screen.root_depth, screen.root_visual, None)
        };
        let id = c.generate_id().whatever_context("Allocate XID")?;
        c.create_window(
            depth,
            id,
            screen.root,
            x,
            y,
            w,
            h,
            0,
            WindowClass::INPUT_OUTPUT,
            visual,
            &aux,
        )
        .whatever_context("Create X11 window")?
        .check()
        .whatever_context("Validate X11 visual")?;
        let surface = Arc::new(Surface {
            conn: self.conn.clone(),
            screen: self.screen as i32,
            id: id.try_into().unwrap(),
            visual: visual.try_into().unwrap(),
            colormap,
            extent: std::sync::Mutex::new([w.into(), h.into()]),
            scale,
        });
        let mut hints = WmSizeHints::new();
        let size = |(w, h)| (i32::from(px(w)), i32::from(px(h)));
        hints.min_size = opts.min_inner_size.map(size);
        hints.max_size = opts.max_inner_size.map(size);
        if !opts.resizable {
            hints.min_size = Some(size(opts.initial_inner_size));
            hints.max_size = hints.min_size;
        }
        hints
            .set_normal_hints(c, id)
            .whatever_context("Set window constraints")?;
        c.change_property32(
            PropMode::REPLACE,
            id,
            a.WM_PROTOCOLS,
            AtomEnum::ATOM,
            &[a.WM_DELETE_WINDOW],
        )
        .whatever_context("Set WM protocols")?;
        c.change_property32(
            PropMode::REPLACE,
            id,
            a._NET_WM_PID,
            AtomEnum::CARDINAL,
            &[std::process::id()],
        )
        .whatever_context("Set window owner")?;
        if let Some((size, pixels)) = opts.icon.as_ref().and_then(|icon| icon.rgba()) {
            // Adapted from winit-x11/src/util/icon.rs (Apache-2.0, d597ced770f3263f66ab901cc27bf7984e314465).
            // x11rb takes u32 cardinals. Pack straight ARGB without raw pointer casts.
            let mut data = Vec::with_capacity(2 + pixels.len() / 4);
            data.extend([size, size]);
            data.extend(
                pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|&[r, g, b, a]| u32::from_be_bytes([a, r, g, b])),
            );
            // Stay within the core protocol request limit on servers without BIG-REQUESTS.
            for (i, chunk) in data.chunks(60 * 1024).enumerate() {
                let mode = if i == 0 {
                    PropMode::REPLACE
                } else {
                    PropMode::APPEND
                };
                c.change_property32(mode, id, a._NET_WM_ICON, AtomEnum::CARDINAL, chunk)
                    .whatever_context("Set window icon")?;
            }
        }
        let class = opts.app_id.as_deref().unwrap_or("plico").replace('\0', "");
        c.change_property8(
            PropMode::REPLACE,
            id,
            AtomEnum::WM_CLASS,
            AtomEnum::STRING,
            format!("{class}\0{class}\0").as_bytes(),
        )
        .whatever_context("Set X11 application class")?;
        if let Some(owner) = modal {
            for (name, kind, value) in [
                (AtomEnum::WM_TRANSIENT_FOR.into(), AtomEnum::WINDOW, owner),
                (a._NET_WM_STATE, AtomEnum::ATOM, a._NET_WM_STATE_MODAL),
                (
                    a._NET_WM_WINDOW_TYPE,
                    AtomEnum::ATOM,
                    a._NET_WM_WINDOW_TYPE_DIALOG,
                ),
            ] {
                c.change_property32(PropMode::REPLACE, id, name, kind, &[value])
                    .whatever_context("Set modal dialog hints")?;
            }
        }
        if popup.is_some() {
            c.change_property32(
                PropMode::REPLACE,
                id,
                a._NET_WM_WINDOW_TYPE,
                AtomEnum::ATOM,
                &[a._NET_WM_WINDOW_TYPE_POPUP_MENU],
            )
            .whatever_context("Set popup type")?;
        }
        if opts.input_mode == WindowInputMode::Passthrough {
            shape::rectangles(
                c,
                shape::SO::SET,
                shape::SK::INPUT,
                ClipOrdering::UNSORTED,
                id,
                0,
                0,
                &[],
            )
            .whatever_context("Set empty input shape")?;
        }
        let mut client = Client {
            surface,
            render: Default::default(),
            events: Default::default(),
            previous: None,
            close: false,
            dirty: true,
            parent: plico_window::DialogParent::x11(id),
            windowed: (width, height),
            popup: popup.is_some(),
            cursor: None,
            edge: None,
            buttons: 0,
            incoming: None,
            pointer: [0; 2],
            unmapped: false,
            metrics: WindowMetrics {
                window_key: key,
                logical_width: width,
                logical_height: height,
                physical_width: w.into(),
                physical_height: h.into(),
                scale_factor: scale,
                ..Default::default()
            },
            opts,
        };
        client.command(WindowCommand::RestoreTitle, screen.root, a);
        client.command(
            WindowCommand::SetDecorations(client.opts.decorations),
            screen.root,
            a,
        );
        c.change_property32(PropMode::REPLACE, id, a.XdndAware, AtomEnum::ATOM, &[5])
            .whatever_context("Enable XDND")?;
        c.map_window(id).whatever_context("Map X11 window")?;
        if client.opts.maximized {
            client.command(WindowCommand::SetMaximized(true), screen.root, a);
        }
        if client.opts.fullscreen {
            client.command(WindowCommand::SetFullscreen(true), screen.root, a);
        }
        if client.opts.window_level != WindowLevel::Normal {
            client.command(
                WindowCommand::SetWindowLevel(client.opts.window_level),
                screen.root,
                a,
            );
        }
        self.windows.insert(key, client);
        Ok(())
    }
}
impl Client {
    pub fn command(&mut self, cmd: WindowCommand, root: Window, a: &Atoms) {
        use WindowCommand::*;
        let id = self.surface.id.get();
        let c = self.surface.conn.as_ref();
        let send = |atom, data: [u32; 5]| {
            let msg = ClientMessageEvent::new(32, id, atom, data);
            let _ = c.send_event(
                false,
                root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                msg,
            );
        };
        let state = |op, first, second| send(a._NET_WM_STATE, [op, first, second, 1, 0]);
        match cmd {
            Close => self.close = true,
            RequestAttention => state(1, a._NET_WM_STATE_DEMANDS_ATTENTION, 0),
            Show => send(a._NET_ACTIVE_WINDOW, [1, 0, 0, 0, 0]),
            StartDragging => self.moveresize(root, a._NET_WM_MOVERESIZE, 8),
            Minimize => send(a.WM_CHANGE_STATE, [3, 0, 0, 0, 0]),
            SetMaximized(_) | ToggleMaximized => state(
                if let SetMaximized(v) = cmd {
                    v.into()
                } else {
                    2
                },
                a._NET_WM_STATE_MAXIMIZED_VERT,
                a._NET_WM_STATE_MAXIMIZED_HORZ,
            ),
            SetFullscreen(_) | ToggleFullscreen => state(
                if let SetFullscreen(v) = cmd {
                    v.into()
                } else {
                    2
                },
                a._NET_WM_STATE_FULLSCREEN,
                0,
            ),
            SetWindowLevel(level) => {
                state(
                    (level == WindowLevel::AlwaysOnTop).into(),
                    a._NET_WM_STATE_ABOVE,
                    0,
                );
                state(
                    (level == WindowLevel::AlwaysOnBottom).into(),
                    a._NET_WM_STATE_BELOW,
                    0,
                );
            }
            SetTitlebarOverlay(_) | SetTitlebarHeight(_) => {}
            SetDecorations(v) => {
                self.dirty |= self.opts.decorations != v;
                self.opts.decorations = v;
                let _ = c.change_property32(
                    PropMode::REPLACE,
                    id,
                    a._MOTIF_WM_HINTS,
                    a._MOTIF_WM_HINTS,
                    &[2, 0, v.into(), 0, 0],
                );
            }
            SetTitle(_) | RestoreTitle => {
                let title = if let SetTitle(t) = cmd {
                    t
                } else {
                    self.opts.title.clone()
                };
                let _ = c.change_property8(
                    PropMode::REPLACE,
                    id,
                    a._NET_WM_NAME,
                    a.UTF8_STRING,
                    title.as_bytes(),
                );
                let _ = c.change_property8(
                    PropMode::REPLACE,
                    id,
                    AtomEnum::WM_NAME,
                    AtomEnum::STRING,
                    title.as_bytes(),
                );
            }
        }
    }
}
