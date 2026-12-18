use smithay_client_toolkit::{seat::pointer::CursorIcon, shm::Shm};
use std::{
    collections::{HashMap, hash_map::Entry},
    time::{Duration, Instant},
};
use wayland_client::{Connection, Proxy, protocol::wl_surface::WlSurface};
use wayland_cursor::{Cursor, CursorImageBuffer, CursorTheme};

#[derive(Default)]
pub(super) struct Images(HashMap<u32, CursorTheme>);

impl Images {
    pub fn get(
        &mut self,
        conn: &Connection,
        shm: &Shm,
        icon: CursorIcon,
        scale: u32,
    ) -> Option<ThemedCursor> {
        let theme = match self.0.entry(scale) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let name = std::env::var("XCURSOR_THEME").unwrap_or_else(|_| "default".to_owned());
                let size = std::env::var("XCURSOR_SIZE")
                    .ok()
                    .and_then(|size| size.parse::<u32>().ok())
                    .unwrap_or(24)
                    .clamp(1, 256);
                entry.insert(
                    CursorTheme::load_from_name(conn, shm.wl_shm().clone(), &name, size * scale)
                        .ok()?,
                )
            }
        };
        std::iter::once(icon.name())
            .chain(icon.alt_names().iter().copied())
            .chain([CursorIcon::Default.name(), "left_ptr"])
            .find_map(|name| {
                let cursor = theme.get_cursor(name)?;
                Some(ThemedCursor {
                    first: cursor[0].clone(),
                    animation: Animation::new(cursor, Instant::now()),
                })
            })
    }
}

pub(super) struct ThemedCursor {
    pub first: CursorImageBuffer,
    pub animation: Option<Animation>,
}

pub(super) struct Animation {
    cursor: Cursor,
    started: Instant,
    period_ms: u64,
    current: usize,
    pub deadline: Instant,
}

impl Animation {
    fn new(cursor: &Cursor, now: Instant) -> Option<Self> {
        if cursor.image_count() < 2 {
            return None;
        }
        let period_ms = (0..cursor.image_count())
            .map(|index| Self::duration(&cursor[index]))
            .sum();
        Some(Self {
            cursor: cursor.clone(),
            started: now,
            period_ms,
            current: 0,
            deadline: now + Duration::from_millis(Self::duration(&cursor[0])),
        })
    }

    fn duration(image: &CursorImageBuffer) -> u64 {
        u64::from(image.delay().max(1))
    }

    pub fn advance(&mut self, now: Instant) -> Option<&CursorImageBuffer> {
        if now < self.deadline {
            return None;
        }
        let elapsed = now.saturating_duration_since(self.started).as_millis() as u64;
        let phase = elapsed % self.period_ms;
        let mut end = 0;
        for index in 0..self.cursor.image_count() {
            let image = &self.cursor[index];
            end += Self::duration(image);
            if phase < end {
                self.deadline = self.started + Duration::from_millis(elapsed - phase + end);
                return (std::mem::replace(&mut self.current, index) != index).then_some(image);
            }
        }
        None
    }
}

pub(super) fn attach_image(
    surface: &WlSurface,
    image: &CursorImageBuffer,
    scale: u32,
) -> (i32, i32) {
    let (width, height) = image.dimensions();
    let buffer_scale =
        if surface.version() >= 3 && width.is_multiple_of(scale) && height.is_multiple_of(scale) {
            scale as i32
        } else {
            1
        };
    if surface.version() >= 3 {
        surface.set_buffer_scale(buffer_scale);
    }
    surface.attach(Some(image), 0, 0);
    if surface.version() >= 4 {
        surface.damage_buffer(0, 0, width as i32, height as i32);
    } else {
        surface.damage(
            0,
            0,
            width as i32 / buffer_scale,
            height as i32 / buffer_scale,
        );
    }
    surface.commit();
    let (x, y) = image.hotspot();
    (x as i32 / buffer_scale, y as i32 / buffer_scale)
}

// A monochrome arrow for compositors without cursor-shape and systems without
// a usable Xcursor theme. The tip is one logical pixel inside the buffer.
const ARROW: &[&[u8]] = &[
    b"",
    b" #",
    b" ##",
    b" #.#",
    b" #..#",
    b" #...#",
    b" #....#",
    b" #.....#",
    b" #......#",
    b" #.......#",
    b" #........#",
    b" #.....#####",
    b" #..#..#",
    b" #.# #..#",
    b" ##  #..#",
    b" #    #..#",
    b"      #..#",
    b"       ##",
    b"",
];
pub(super) const ARROW_HOTSPOT: (i32, i32) = (1, 1);

pub(super) fn ensure_arrow(
    surface: &WlSurface,
    shm: &Shm,
    scale: i32,
    attached_scale: &mut Option<i32>,
) -> bool {
    let scale = if surface.version() >= 3 {
        scale.clamp(1, 8)
    } else {
        1
    };
    if *attached_scale == Some(scale) {
        return true;
    }

    const WIDTH: i32 = 13;
    let width = WIDTH * scale;
    let height = ARROW.len() as i32 * scale;
    let mut pixels = vec![0; (width * height * 4) as usize];
    for (y, row) in pixels.chunks_exact_mut((width * 4) as usize).enumerate() {
        let mask = ARROW[y / scale as usize];
        for (x, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            match mask.get(x / scale as usize) {
                Some(b'#') => pixel.copy_from_slice(&[0, 0, 0, 255]),
                Some(b'.') => pixel.fill(255),
                _ => {}
            }
        }
    }
    let Some(buffer) = super::icon::rgba_buffer(shm, width as u32, height as u32, &pixels) else {
        return false;
    };
    if buffer.attach_to(surface).is_err() {
        return false;
    }
    if surface.version() >= 3 {
        surface.set_buffer_scale(scale);
    }
    if surface.version() >= 4 {
        surface.damage_buffer(0, 0, width, height);
    } else {
        surface.damage(0, 0, width / scale, height / scale);
    }
    surface.commit();
    *attached_scale = Some(scale);
    true
}
