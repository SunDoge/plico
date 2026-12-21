use plico::{DropAction, DropData, DropFormat, NativeDragEvent, NativeDragOffer, NativeDrop};
use plico_renderer::{Scene, TextContext, UiEvent, testing::draw_frame};
use plico_tree::prelude::*;

#[derive(Default)]
struct Picture {
    disabled: bool,
    received: Vec<NativeDrop>,
}

impl TreeView for Picture {
    fn show(&mut self, ui: &mut Ui) {
        let response = plico_ui::image_well("Avatar")
            .disabled(self.disabled)
            .show(ui, |_| {});
        self.received.extend(response.dropped);
    }
}

#[test]
fn picture_negotiates_only_images_and_files_and_consumes_a_drop_once() {
    for disabled in [false, true] {
        let mut source = TreeSource::new(Picture {
            disabled,
            ..Default::default()
        });
        let mut text = TextContext::new();
        draw_frame(&mut source, &mut Scene::new(), &mut text, (160, 160), 1.);
        let mut offer = NativeDragOffer {
            id: 1,
            position: Some([20., 20.]),
            formats: vec![DropFormat::Text],
            proposed_action: Some(DropAction::Copy),
        };
        assert!(
            source
                .dispatch(
                    &mut text,
                    UiEvent::NativeDrag(NativeDragEvent::Hover(offer.clone()))
                )
                .native_drop
                .unwrap()
                .formats
                .is_empty()
        );
        offer.formats.extend([DropFormat::Png, DropFormat::UriList]);
        let request = source.dispatch(
            &mut text,
            UiEvent::NativeDrag(NativeDragEvent::RequestDrop(offer)),
        );
        if disabled {
            assert!(request.native_drop.unwrap().formats.is_empty());
            continue;
        }
        assert_eq!(
            request.native_drop.unwrap().formats,
            [DropFormat::Png, DropFormat::UriList]
        );
        let payload = NativeDrop {
            data: vec![DropData::Png(vec![1, 2, 3].into())],
            action: Some(DropAction::Copy),
        };
        for _ in 0..2 {
            source.dispatch(
                &mut text,
                UiEvent::NativeDrag(NativeDragEvent::Drop {
                    id: 1,
                    drop: Some(payload.clone()),
                }),
            );
        }
        assert_eq!(source.view.received, [payload]);
    }
}
