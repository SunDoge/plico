//! Export xdg toplevels on the same Wayland queue used to dispatch the window.
use super::*;
use wayland_client::{Dispatch, QueueHandle, globals::GlobalList};
use wayland_protocols::xdg::foreign::{
    zv1::client::{
        zxdg_exported_v1::{self, ZxdgExportedV1},
        zxdg_exporter_v1::ZxdgExporterV1,
    },
    zv2::client::{
        zxdg_exported_v2::{self, ZxdgExportedV2},
        zxdg_exporter_v2::ZxdgExporterV2,
    },
};

pub(super) enum Exporter {
    V2(ZxdgExporterV2),
    V1(ZxdgExporterV1),
}

impl Exporter {
    pub fn bind(globals: &GlobalList, qh: &QueueHandle<State>) -> Option<Self> {
        globals
            .bind(qh, 1..=1, ())
            .ok()
            .map(Self::V2)
            .or_else(|| globals.bind(qh, 1..=1, ()).ok().map(Self::V1))
    }
}

enum Exported {
    V2(ZxdgExportedV2),
    V1(ZxdgExportedV1),
}

pub(super) struct Export {
    object: Option<Exported>,
    pub parent: plico_window::DialogParent,
}

impl Export {
    pub fn new(exporter: Option<&Exporter>, surface: &WlSurface, qh: &QueueHandle<State>) -> Self {
        match exporter {
            Some(exporter) => {
                let parent = plico_window::DialogParent::pending();
                let object = match exporter {
                    Exporter::V2(v2) => {
                        Exported::V2(v2.export_toplevel(surface, qh, parent.clone()))
                    }
                    Exporter::V1(v1) => Exported::V1(v1.export(surface, qh, parent.clone())),
                };
                Self {
                    object: Some(object),
                    parent,
                }
            }
            None => Self {
                object: None,
                parent: plico_window::DialogParent::unexported(),
            },
        }
    }
}

impl Drop for Export {
    fn drop(&mut self) {
        self.parent.close();
        match &self.object {
            Some(Exported::V2(v2)) => v2.destroy(),
            Some(Exported::V1(v1)) => v1.destroy(),
            None => {}
        }
    }
}

wayland_client::delegate_noop!(State: ignore ZxdgExporterV2);
wayland_client::delegate_noop!(State: ignore ZxdgExporterV1);
impl Dispatch<ZxdgExportedV1, plico_window::DialogParent> for State {
    fn event(
        _: &mut Self,
        _: &ZxdgExportedV1,
        event: zxdg_exported_v1::Event,
        parent: &plico_window::DialogParent,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zxdg_exported_v1::Event::Handle { handle } = event {
            parent.resolve((!handle.is_empty()).then_some(handle));
        }
    }
}

impl Dispatch<ZxdgExportedV2, plico_window::DialogParent> for State {
    fn event(
        _: &mut Self,
        _: &ZxdgExportedV2,
        event: zxdg_exported_v2::Event,
        parent: &plico_window::DialogParent,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zxdg_exported_v2::Event::Handle { handle } = event {
            parent.resolve((!handle.is_empty()).then_some(handle));
        }
    }
}
