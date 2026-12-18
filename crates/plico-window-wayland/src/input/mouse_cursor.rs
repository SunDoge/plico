//! Cursor resource teardown follows SCTK 0.21.1's ThemedPointer at
//! ed43e40d32ef5e0bf09187606792639d3320b914 (licenses/SCTK-MIT.txt).
use super::{MouseCursor, PointerData, Shm};
use crate::cursor::{self, Images};
use smithay_client_toolkit::seat::pointer::CursorIcon;
use std::time::Instant;
use wayland_client::{
    Connection, Proxy,
    protocol::{wl_pointer::WlPointer, wl_surface::WlSurface},
};
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::{
    Shape, WpCursorShapeDeviceV1,
};

pub(super) struct MousePointer {
    pointer: WlPointer,
    surface: WlSurface,
    shape: Option<WpCursorShapeDeviceV1>,
    images: Images,
    scale: i32,
    fallback_scale: Option<i32>,
    animation: Option<cursor::Animation>,
}

impl MousePointer {
    pub fn new(
        pointer: WlPointer,
        surface: WlSurface,
        shape: Option<WpCursorShapeDeviceV1>,
    ) -> Self {
        Self {
            pointer,
            surface,
            shape,
            images: Images::default(),
            scale: 1,
            fallback_scale: None,
            animation: None,
        }
    }

    pub fn pointer(&self) -> &WlPointer {
        &self.pointer
    }

    pub fn surface(&self) -> &WlSurface {
        &self.surface
    }

    pub fn rescale(&mut self, scale: i32) -> bool {
        let scale = scale.clamp(1, 8);
        std::mem::replace(&mut self.scale, scale) != scale && self.shape.is_none()
    }

    pub fn set_cursor(&mut self, conn: &Connection, cursor: MouseCursor, shm: &Shm) -> bool {
        self.stop_animation();
        let Some(serial) = self.enter_serial() else {
            return false;
        };
        let MouseCursor::Icon(icon) = cursor else {
            self.pointer.set_cursor(serial, None, 0, 0);
            return true;
        };
        if let Some(device) = &self.shape
            && let Some(shape) = shape(icon)
        {
            device.set_shape(serial, shape);
            return true;
        }
        let (x, y) = if let Some(image) = self.images.get(conn, shm, icon, self.scale as u32) {
            self.fallback_scale = None;
            self.animation = image.animation;
            cursor::attach_image(&self.surface, &image.first, self.scale as u32)
        } else if cursor::ensure_arrow(&self.surface, shm, self.scale, &mut self.fallback_scale) {
            cursor::ARROW_HOTSPOT
        } else {
            return false;
        };
        self.pointer.set_cursor(serial, Some(&self.surface), x, y);
        true
    }

    pub fn stop_animation(&mut self) {
        self.animation = None;
    }

    pub fn cursor_deadline(&self) -> Option<Instant> {
        self.animation.as_ref().map(|a| a.deadline)
    }

    pub fn animate_cursor(&mut self, now: Instant) {
        if let Some(serial) = self.enter_serial()
            && let Some(image) = self.animation.as_mut().and_then(|a| a.advance(now))
        {
            let (x, y) = cursor::attach_image(&self.surface, image, self.scale as u32);
            self.pointer.set_cursor(serial, Some(&self.surface), x, y);
        }
    }

    fn enter_serial(&self) -> Option<u32> {
        self.pointer
            .data::<PointerData<()>>()
            .and_then(PointerData::latest_enter_serial)
    }
}

impl Drop for MousePointer {
    fn drop(&mut self) {
        if let Some(device) = &self.shape {
            device.destroy();
        }
        if self.pointer.version() >= 3 {
            self.pointer.release();
        }
        self.surface.destroy();
    }
}

fn shape(icon: CursorIcon) -> Option<Shape> {
    Some(match icon {
        CursorIcon::Default => Shape::Default,
        CursorIcon::Pointer => Shape::Pointer,
        CursorIcon::Text => Shape::Text,
        CursorIcon::Crosshair => Shape::Crosshair,
        CursorIcon::Move => Shape::Move,
        CursorIcon::Wait => Shape::Wait,
        CursorIcon::NotAllowed => Shape::NotAllowed,
        CursorIcon::Grab => Shape::Grab,
        CursorIcon::Grabbing => Shape::Grabbing,
        CursorIcon::EwResize => Shape::EwResize,
        CursorIcon::NsResize => Shape::NsResize,
        CursorIcon::NResize => Shape::NResize,
        CursorIcon::NeResize => Shape::NeResize,
        CursorIcon::EResize => Shape::EResize,
        CursorIcon::SeResize => Shape::SeResize,
        CursorIcon::SResize => Shape::SResize,
        CursorIcon::SwResize => Shape::SwResize,
        CursorIcon::WResize => Shape::WResize,
        CursorIcon::NwResize => Shape::NwResize,
        _ => return None,
    })
}
