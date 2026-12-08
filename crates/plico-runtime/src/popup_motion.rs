//! Retained optical motion for anchored glass. The host clock is the only time source.
use std::time::Duration;

use plico::materials::{PopupList, PopupMorph};

pub(super) enum PopupMotion {
    Morph(PopupMorph),
    List(PopupList),
}

impl PopupMotion {
    pub(super) fn new(centered: bool) -> Self {
        if centered {
            Self::Morph(PopupMorph::default())
        } else {
            Self::List(PopupList::default())
        }
    }
    pub(super) fn sample(&mut self, now: Duration, open: bool) -> bool {
        match self {
            Self::Morph(morph) => morph.sample(now, open),
            Self::List(list) => list.sample(now, open),
        }
    }

    pub(super) fn open_at_rest(centered: bool, now: Duration) -> Self {
        if centered {
            Self::Morph(PopupMorph::open_at_rest(now))
        } else {
            Self::List(PopupList::open_at_rest(now))
        }
    }
}
