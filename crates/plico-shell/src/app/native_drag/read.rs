//! Collect platform representations in destination order, including incremental transfers.
use super::*;

pub(super) struct PendingDrop {
    pub(super) reads: Vec<DropRead>,
}

pub(super) struct DropRead {
    pub(super) format: DropFormat,
    pub(super) serial: Option<AsyncRequestSerial>,
    pub(super) data: Option<DropData>,
}

impl PendingDrop {
    pub(super) fn take_drop(&mut self, action: Option<DropAction>) -> Option<NativeDrop> {
        if self.reads.iter().any(|read| read.serial.is_some()) {
            return None;
        }
        Some(NativeDrop {
            action,
            data: self
                .reads
                .iter_mut()
                .map(|read| read.data.take())
                .collect::<Option<Vec<_>>>()
                .unwrap_or_default(),
        })
    }
}

impl DropRead {
    pub(super) fn receive(&mut self, result: std::io::Result<DropData>) {
        if result
            .as_ref()
            .is_err_and(|e| e.kind() == std::io::ErrorKind::WouldBlock)
        {
            return;
        }
        self.serial = None;
        self.data = result.ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Error, ErrorKind};

    #[test]
    fn would_block_waits_for_the_same_serial_and_failure_discards_sibling_formats() {
        let serial = AsyncRequestSerial::get();
        let mut pending = PendingDrop {
            reads: vec![
                DropRead {
                    format: DropFormat::Text,
                    serial: None,
                    data: Some(DropData::Text("text".into())),
                },
                DropRead {
                    format: DropFormat::UriList,
                    serial: Some(serial),
                    data: None,
                },
            ],
        };
        pending.reads[1].receive(Err(Error::from(ErrorKind::WouldBlock)));
        assert_eq!(pending.reads[1].serial, Some(serial));
        assert!(pending.take_drop(Some(DropAction::Move)).is_none());
        pending.reads[1].receive(Err(Error::from(ErrorKind::InvalidData)));
        assert!(
            pending
                .take_drop(Some(DropAction::Move))
                .unwrap()
                .data
                .is_empty()
        );
    }
}
