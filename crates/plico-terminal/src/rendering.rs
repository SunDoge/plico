use super::*;

pub(super) fn vello_color(color: TerminalColor) -> Color {
    let [r, g, b, a] = color.components();
    Color::from_rgba8(r, g, b, a)
}

pub(super) fn cell_text(square: Square, extra: Option<&Extras>) -> String {
    let mut text = String::from(square.c());
    if let Some(extra) = extra {
        text.extend(extra.zerowidth.iter().copied());
    }
    text
}

pub(super) fn selection_contains_square(
    selection: SelectionRange,
    point: Pos,
    square: Square,
) -> bool {
    if selection.contains(point) {
        return true;
    }

    match square.wide() {
        Wide::Wide => selection.contains(Pos::new(point.row, point.col + 1)),
        Wide::Spacer if point.col.0 > 0 => {
            selection.contains(Pos::new(point.row, Column(point.col.0 - 1)))
        }
        _ => false,
    }
}

pub(super) fn cursor_visual(
    focused: bool,
    cursor_on: bool,
    shape: CursorShape,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> Option<CursorVisual> {
    if shape == CursorShape::Hidden || (focused && !cursor_on) {
        return None;
    }
    if !focused {
        return Some(CursorVisual::Hollow(Rect::new(
            x + 0.5,
            y + 0.5,
            x + width - 0.5,
            y + height - 0.5,
        )));
    }

    let rect = match shape {
        CursorShape::Beam => Rect::new(x, y, x + 2.0, y + height),
        CursorShape::Underline => Rect::new(x, y + height - 2.0, x + width, y + height),
        CursorShape::Block => Rect::new(x, y, x + width, y + height),
        CursorShape::Hidden => unreachable!(),
    };
    Some(CursorVisual::Filled(rect))
}

pub(super) fn cell_fill_rect(
    column: usize,
    row: usize,
    cell_width: f32,
    line_height: f32,
    device_scale: f64,
) -> Rect {
    let scale = device_scale.max(f64::EPSILON);
    let snap = |logical: f64| (logical * scale).round() / scale;
    let width = f64::from(cell_width);
    let height = f64::from(line_height);
    Rect::new(
        snap(column as f64 * width),
        snap(row as f64 * height),
        snap((column + 1) as f64 * width),
        snap((row + 1) as f64 * height),
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_cell_decorations(
    scene: &mut Scene,
    column: usize,
    y: f32,
    cell_width: f32,
    line_height: f32,
    style: Style,
    foreground: Color,
    colors: &TermColors,
    theme_foreground: TerminalColor,
    theme_background: TerminalColor,
    decoration_override: Option<Color>,
) {
    if !style.flags.intersects(
        StyleFlags::STRIKEOUT
            | StyleFlags::DOUBLE_UNDERLINE
            | StyleFlags::DOTTED_UNDERLINE
            | StyleFlags::DASHED_UNDERLINE
            | StyleFlags::UNDERCURL
            | StyleFlags::UNDERLINE,
    ) {
        return;
    }
    let (strike_color, underline_color) = decoration_colors(
        style,
        foreground,
        colors,
        theme_foreground,
        theme_background,
        decoration_override,
    );
    let x = column as f32 * cell_width;
    let end = x + cell_width;
    let mut line = |color, left: f32, right: f32, top: f32| {
        scene.fill_shape(
            color,
            &Rect::new(left as f64, top as f64, right as f64, (top + 1.) as f64),
        );
    };
    if style.flags.contains(StyleFlags::STRIKEOUT) {
        line(strike_color, x, end, y + line_height * 0.52);
    }

    let bottom = y + line_height - 2.;
    let mut pattern = |length: f32, advance: f32, curl: bool| {
        let mut left = x;
        let mut high = curl;
        while left < end {
            let top = if high { bottom - 1. } else { bottom };
            line(underline_color, left, (left + length).min(end), top);
            left += advance;
            high = curl && !high;
        }
    };
    let flags = style.flags;
    if flags.contains(StyleFlags::DOUBLE_UNDERLINE) {
        line(underline_color, x, end, bottom - 2.);
        line(underline_color, x, end, bottom);
    } else if flags.contains(StyleFlags::DOTTED_UNDERLINE) {
        pattern(1., 2., false);
    } else if flags.contains(StyleFlags::DASHED_UNDERLINE) {
        pattern(3., 5., false);
    } else if flags.contains(StyleFlags::UNDERCURL) {
        pattern(2., 2., true);
    } else if flags.contains(StyleFlags::UNDERLINE) {
        line(underline_color, x, end, bottom);
    }
}

pub(super) fn decoration_colors(
    style: Style,
    foreground: Color,
    colors: &TermColors,
    theme_foreground: TerminalColor,
    theme_background: TerminalColor,
    decoration_override: Option<Color>,
) -> (Color, Color) {
    let strike = decoration_override.unwrap_or(foreground);
    let underline = decoration_override
        .or_else(|| {
            style.underline_color.map(|color| {
                terminal_ansi_color(color, true, colors, theme_foreground, theme_background)
            })
        })
        .unwrap_or(foreground);
    (strike, underline)
}

pub(super) fn terminal_ansi_color(
    color: AnsiColor,
    foreground: bool,
    colors: &TermColors,
    theme_foreground: TerminalColor,
    theme_background: TerminalColor,
) -> Color {
    vello_color(color::resolve_ansi_color(
        color,
        foreground,
        colors,
        theme_foreground,
        theme_background,
    ))
}

pub(super) fn terminal_indexed_color(index: u8, colors: &TermColors) -> Color {
    vello_color(color::terminal_indexed_color(index, colors))
}

pub(super) fn dim(color: Color) -> Color {
    let [r, g, b, a] = color.to_rgba8().to_u8_array();
    Color::from_rgba8(
        (r as f32 * 0.66) as u8,
        (g as f32 * 0.66) as u8,
        (b as f32 * 0.66) as u8,
        a,
    )
}
