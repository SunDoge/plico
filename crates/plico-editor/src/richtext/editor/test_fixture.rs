use crate::richtext::{Attachment, Attributes, Paragraph, Run, Text};
use plico::Align;

/// Exercise mixed font sizes and sparse inline boxes in the same centered paragraph.
pub(super) fn centered_sample(
    count: usize,
    [width, height]: [f32; 2],
    append: impl Fn(&mut Vec<Run>, usize, f32),
) -> Text {
    let mut runs = Vec::new();
    for index in 0..count {
        append(&mut runs, index, if index % 7 == 0 { 23. } else { 0. });
        if index % 31 == 0 {
            runs.push(Run::new(
                "\u{fffc}",
                Attributes {
                    attachment: Some(Attachment {
                        image: None,
                        width,
                        height,
                        name: "inline".into(),
                        url: "local".into(),
                    }),
                    ..Default::default()
                },
            ));
        }
    }
    let mut paragraph = Paragraph {
        runs,
        ..Default::default()
    };
    paragraph.style.align = Align::Center;
    Text::from_paragraphs([paragraph])
}
