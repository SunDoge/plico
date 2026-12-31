//! Text transfers for standalone hosts. Keep X11 ownership alive for the
//! lifetime of the window. Wayland must use its own connection and input seat.
use crate::error::{Result, host};
use std::{cell::RefCell, collections::VecDeque, rc::Rc};

#[derive(Default)]
pub(super) struct Clipboard {
    #[cfg(target_os = "linux")]
    seat: Option<(
        Rc<dyn plico_window::Clipboard>,
        plico_renderer::WakeCallback,
    )>,
    system: Option<arboard::Clipboard>,
    replies: VecDeque<Rc<RefCell<Option<String>>>>,
}

impl Clipboard {
    #[cfg(target_os = "linux")]
    pub fn bind(
        &mut self,
        transport: Option<Rc<dyn plico_window::Clipboard>>,
        wake: plico_renderer::WakeCallback,
    ) {
        self.seat = transport.map(|transport| (transport, wake));
    }

    pub fn cancel_pastes(&mut self) {
        self.replies.clear();
    }

    pub fn take_paste(&mut self) -> Option<String> {
        let text = self.replies.front()?.borrow_mut().take()?;
        self.replies.pop_front();
        Some(text)
    }

    pub fn pending(&self) -> usize {
        self.replies.len()
    }

    pub fn request(&mut self, write: Option<&str>) -> Result<()> {
        #[cfg(target_os = "linux")]
        if let Some((seat, wake)) = &self.seat {
            if let Some(value) = write {
                return seat
                    .write([("text/plain".to_owned(), value.as_bytes().to_vec())].into())
                    .map_err(host);
            }
            const FORMATS: [&str; 3] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"];
            let result = Rc::new(RefCell::new(None));
            self.replies.push_back(result.clone());
            let wake = wake.clone();
            let offered = seat.formats();
            let formats = FORMATS
                .iter()
                .filter_map(|m| offered.iter().find(|n| n.as_str() == *m))
                .take(1)
                .cloned()
                .collect();
            seat.read(
                formats,
                Box::new(move |data| {
                    let text = data
                        .into_values()
                        .next()
                        .and_then(|bytes| String::from_utf8(bytes).ok());
                    result.replace(Some(text.unwrap_or_default()));
                    wake();
                }),
            );
            return Ok(());
        }
        let clipboard = match &mut self.system {
            Some(clipboard) => clipboard,
            None => self.system.insert(arboard::Clipboard::new().map_err(host)?),
        };
        if let Some(value) = write {
            clipboard.set_text(value).map_err(host)?;
        } else {
            let text = match clipboard.get_text() {
                Ok(text) => text,
                Err(arboard::Error::ContentNotAvailable) => String::new(),
                Err(error) => return Err(host(error)),
            };
            self.replies.push_back(Rc::new(RefCell::new(Some(text))));
        }
        Ok(())
    }
}
