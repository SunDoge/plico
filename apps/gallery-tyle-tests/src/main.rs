//! Headless interaction tests. Load the scripts at runtime so edits need no relink.
mod controls;

use controls::*;
use std::{error::Error, path::Path};
use tyle::{
    Host, Module, Value, Vm,
    vm::{Frame, Slot},
};

// One allowlist drives both the checked SDK and each fresh VM's grants.
macro_rules! imports {
    ($($name:ident),+ $(,)?) => {
        fn sdk() -> Result<String, tyle::BindError> {
            Host::new().exports(tyle::exports![$($name => 100),+]).sdk()
        }

        fn install(module: &Module, vm: &mut Vm<'_, '_>) -> Result<(), tyle::Trap> {
            $($name::grant(module, &mut vm.runtime, 100)?;)+
            vm.runtime.link(module)
        }
    };
}

macro_rules! host_imports {
    ($($common:ident),+ $(,)?) => {
        #[cfg(feature="gpu-tests")]
        imports!($($common,)+ channel_extent, rgb_bounds, count_rgb, polar_distance, save_frame, changed_pixels, rgb_distance, capture_scale, write_bounds, screenshot, pixels, pixel_index, pixel_position, write_png, png_dimensions, golden_error);
        #[cfg(not(feature="gpu-tests"))]
        imports!($($common),+);
    }
}

host_imports!(
    motion_pending,
    integer_labels,
    menu_labels,
    choose_menu,
    close_menu,
    workspace_state,
    large_text,
    mount_alert,
    alert_state,
    mount_attachment,
    open_companion,
    translate_other_anchor,
    translate_attachment_anchor,
    attachment_layout_runs,
    clipboard_text,
    set_clipboard,
    clipboard_data,
    set_clipboard_data,
    modified_key,
    modified_click,
    modified_click_at,
    mount_checkout,
    mount_editable_filename,
    checkout_state,
    filename_state,
    update_checkout,
    ime_snapshot,
    preedit_selection,
    touch_at,
    pinch,
    pan,
    smart_zoom,
    mount_peer_preview,
    swap_preview,
    try_click,
    mount_mobile_back,
    mount_mobile_navigation,
    system_back,
    back_gesture,
    set_safe_area,
    unicode_scalar,
    failure_context,
    controls_by_role,
    text_bounds,
    mount_gallery,
    is_macos,
    valid_role,
    semantic_click,
    secondary_click,
    plain_label,
    set_window_focus,
    physical_key_down,
    set_accessibility,
    take_announcements,
    take_alerts,
    preview_names,
    mount_preview,
    visible,
    visible_labels,
    has_text,
    advance,
    settle,
    frame_pending,
    reduced_motion,
    scroll_at,
    ime_preedit,
    ime_commit,
    click_nth,
    semantic_click_nth,
    semantic_click_rejected,
    labels_by_role,
    mount_calendar_keyboard,
    mount_calendar_browse,
    mount_date_field,
    mount_calendar_card,
    mount_calendar_cards,
    calendar_card,
    date_field_day,
    calendar_browse_state,
    control_key,
    set_expanded,
    mount_mail_sidebar,
    mount_sidebar_choices,
    mail_sidebar_state,
    sidebar_choice_state,
    reverse_sidebar_choices,
    mount_toolbar_commands,
    mount_toolbar_spacer,
    toolbar_state,
    mount_segments,
    mount_toggle_group,
    selected_segments,
    toggle_group_state,
    set_equal_segments,
    disable_italic_toggle,
    mount_scoped_shortcuts,
    shortcut_activations,
    remove_nested_shortcut,
    mount_cursor_controls,
    mount_scroll_cursor,
    cursor_control_clicks,
    control,
    resize,
    press_at,
    release_at,
    key_down,
    key_up,
    mount_text,
    mount_number,
    mount_decimal,
    number_value,
    decimal_value,
    focus,
    click,
    type_text,
    primary_key,
    shift_key,
    button_disabled,
    move_pointer,
    pointer_cursor,
    mount_slider,
    mount_switch,
    inspect,
    click_at,
    drag,
    key,
    set_value,
);

fn main() -> Result<(), Box<dyn Error>> {
    let suite = if cfg!(feature = "gpu-tests") {
        "gpu"
    } else {
        "tests"
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let helpers = std::fs::read_to_string(root.join("support.tyl"))?;
    let mut declarations = format!("{helpers}\n{}", sdk()?);
    if cfg!(feature = "gpu-tests") {
        declarations.push('\n');
        declarations.push_str(&std::fs::read_to_string(root.join("gpu-support.tyl"))?);
    }
    let mut paths = if let Some(recipe) = std::env::var_os("GALLERY_RECIPE") {
        if !cfg!(feature = "gpu-tests") {
            return Err("Gallery captures require --features gpu-tests".into());
        }
        let out = std::env::var_os("GALLERY_OUTPUT").ok_or("set GALLERY_OUTPUT for captures")?;
        std::fs::create_dir_all(out)?;
        vec![std::path::PathBuf::from(recipe)]
    } else {
        std::fs::read_dir(root.join(suite))?
            .map(|entry| entry.map(|file| file.path()))
            .collect::<Result<Vec<_>, _>>()?
    };
    paths.retain(|path| path.extension().is_some_and(|ext| ext == "tyl"));
    if let Some(stem) = std::env::var_os("GALLERY_MODULE") {
        paths.retain(|path| path.file_stem() == Some(stem.as_os_str()));
    }
    paths.sort();
    if paths.is_empty() {
        return Err("no Tyle test files discovered".into());
    }
    let mut failures = 0;
    for path in paths {
        failures += run(&path, &declarations)?;
    }
    if failures != 0 {
        return Err(format!("{failures} failed Tyle tests").into());
    }
    Ok(())
}

fn run(path: &Path, declarations: &str) -> Result<usize, Box<dyn Error>> {
    println!("{}", path.display());
    let source = std::fs::read_to_string(path)?;
    let program = format!("{source}\n{declarations}");
    let (module, names) = Module::compile_with_tests(&program).map_err(|err| {
        format!(
            "{}:{}: {err} near {:?}",
            path.display(),
            program.as_bytes()[..err.span.start.min(program.len())]
                .iter()
                .filter(|&&c| c == b'\n')
                .count()
                + 1,
            program
                .get(err.span.start..err.span.end)
                .unwrap_or_default()
        )
    })?;
    if names.is_empty() {
        return Err("no Tyle tests discovered".into());
    }
    let mut failures = 0;
    for name in names {
        #[cfg(feature = "gpu-tests")]
        reset_snapshots();
        reset();
        let mut slots =
            vec![Slot::default(); module.slots_for_depth(64).ok_or(tyle::Trap::SlotLimit)?];
        let mut frames = [Frame::default(); 64];
        let mut vm = Vm::new(&module, &mut slots, &mut frames);
        install(&module, &mut vm)?;
        match vm.call(&name, &[], 1_000_000) {
            Ok(Value::Bool(true)) => println!("PASS {name}"),
            result => {
                failures += 1;
                eprintln!("FAIL {name} on {:?}: {result:?}", current_fixture());
            }
        }
    }
    Ok(failures)
}

#[tyle::export]
fn failure_context(message: String) {
    eprintln!("{message}");
}
