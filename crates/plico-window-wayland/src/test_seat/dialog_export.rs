use super::*;
use wayland_protocols::xdg::foreign::{
    zv1::server::{
        zxdg_exported_v1::{self, ZxdgExportedV1},
        zxdg_exporter_v1::{self, ZxdgExporterV1},
    },
    zv2::server::{
        zxdg_exported_v2::{self, ZxdgExportedV2},
        zxdg_exporter_v2::{self, ZxdgExporterV2},
    },
};

globals!(advertise_v1; ZxdgExporterV1 => 1);
globals!(advertise_v2; ZxdgExporterV2 => 1);
requests!(ZxdgExporterV1, |state, req, init| {
    if let zxdg_exporter_v1::Request::Export { id, surface } = req {
        assert!(state.toplevels.contains(&surface));
        init.init(id, ())
            .handle(format!("v1-{}", state.dialog_exports.len()));
        state.dialog_exports.push(("v1", true));
    }
});
requests!(ZxdgExporterV2, |state, req, init| {
    if let zxdg_exporter_v2::Request::ExportToplevel { id, surface } = req {
        assert!(state.toplevels.contains(&surface));
        init.init(id, ())
            .handle(format!("v2-{}", state.dialog_exports.len()));
        state.dialog_exports.push(("v2", true));
    }
});
requests!(ZxdgExportedV1, |state, req, _init| {
    if matches!(req, zxdg_exported_v1::Request::Destroy) {
        state.dialog_exports.push(("v1", false));
    }
});
requests!(ZxdgExportedV2, |state, req, _init| {
    if matches!(req, zxdg_exported_v2::Request::Destroy) {
        state.dialog_exports.push(("v2", false));
    }
});

#[test]
fn dialog_parent_uses_v1_when_v2_is_unavailable_and_follows_the_surface() {
    for supports_v2 in [false, true] {
        let (server, socket) = UnixStream::pair().unwrap();
        let (stop, shutdown) = mpsc::channel::<()>();
        let worker = thread::spawn(move || {
            let mut display = Display::<SeatServer>::new().unwrap();
            let mut handle = display.handle();
            advertise(&handle);
            advertise_v1(&handle);
            if supports_v2 {
                advertise_v2(&handle);
            }
            handle.insert_client(server, Arc::new(())).unwrap();
            let mut state = SeatServer::default();
            while let Err(mpsc::RecvTimeoutError::Timeout) =
                shutdown.recv_timeout(Duration::from_millis(1))
            {
                display.dispatch_clients(&mut state).unwrap();
                display.flush_clients().unwrap();
            }
            state.dialog_exports
        });
        let mut driver =
            WaylandLoop::from_connection(Connection::from_socket(socket).unwrap()).unwrap();
        let key = plico_renderer::platform::initial_window_resource_key(0);
        let version = if supports_v2 { "v2" } else { "v1" };
        for generation in [0, 2] {
            driver.open(key, WindowOptions::new()).unwrap();
            let parent = driver.dialog_parent(key).unwrap();
            assert_eq!(parent.current_handle(), None);
            driver.sync_outputs().unwrap();
            assert_eq!(
                parent.current_handle(),
                Some(format!("{version}-{generation}"))
            );
            driver.remove(key);
            assert!(parent.is_closed());
            assert_eq!(parent.current_handle(), None);
        }
        driver.sync_outputs().unwrap();
        drop(stop);
        assert_eq!(
            worker.join().unwrap(),
            [
                (version, true),
                (version, false),
                (version, true),
                (version, false)
            ]
        );
    }
}
