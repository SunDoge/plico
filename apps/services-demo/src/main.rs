mod service;
fn main() -> Result<(), plico_desktop::DesktopError> {
    plico_desktop::run_tree_with_services(
        plico_app_host::TreeServiceView::new(
            services_demo::Application::default(),
            service::TaskService::new(),
        ),
        plico_desktop::WindowOptions::new()
            .title("Plico · Task workspace")
            .initial_inner_size(620, 520)
            .min_inner_size(520, 480),
        plico_desktop::DesktopServices::interactive(),
    )
}
