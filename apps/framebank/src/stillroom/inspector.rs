//! Info and similar-palette panes for the selected asset.
use super::*;

impl Library {
    #[rustfmt::skip]
    pub(super) fn stillroom_inspector(&mut self, ui: &mut Ui<'_>, asset: &Asset, width: f32) {
        column().width(width).height_full().shrink(0.).gap(10.).show(ui, |ui| {
            row().width_full().height(48.).padding(6.).gap(4.).shrink(0.).show(ui, |ui| {
                let _ = glass_surface(ui, glass(0.76), 24., 0.);
                for (related, label) in [(false, "Info"), (true, "Similar")] {
                    let active = self.related == related;
                    if button(label).key(label).width(0.).grow(1.).height(36.).radius(18.).ghost()
                        .selected(active)
                        .background(if active { Color::Selection } else { Color::rgba(0, 0, 0, 0) }).show(ui)
                        .clicked()
                    {
                        self.related = related;
                    }
                }
            });
            scroll().key(self.related).width_full().height(0.).grow(1.).gap(8.).show(ui, |ui| {
                if self.related {
                    self.stillroom_similar(ui, asset);
                } else {
                    self.stillroom_info(ui, asset);
                }
            });
        });
    }

    #[rustfmt::skip]
    #[component]
    fn stillroom_info(&mut self, ui: &mut Ui<'_>, asset: &Asset) {
        inspector_card(|ui| {
            image(&asset.thumbnail).size(146., 91.).radius(9.).cover(true).show(ui);
            text(asset.title.as_str()).font_size(17.).weight(700).color(TEXT).ellipsis(true).show(ui);
        }).show(ui);
        inspector_card(|ui| {
            row().width_full().align(Align::Center).justify(Justify::SpaceBetween).show(ui, |ui| {
                text("Colors").font_size(13.).weight(650).color(TEXT).show(ui);
                if button("Copy palette").ghost().height(28.).show(ui).clicked() {
                    let colors = asset.palette.iter().copied().map(hex).collect::<Vec<_>>();
                    self.effects.push_back(Effect::Copy(colors.join(", ")));
                    self.notice = "Copied palette".into();
                }
            });
            self.stillroom_swatches(ui, asset);
        }).show(ui);
        inspector_card(|ui| {
            property_field("Collection", asset.group).show(ui);
            property_field("Format", asset.format.as_str()).show(ui);
            property_field("Dimensions", format!("{} × {}", asset.dimensions.0, asset.dimensions.1)).show(ui);
            property_field("File size", byte_label(asset.bytes)).show(ui);
            if asset.kind == Kind::Video {
                property_field("Duration", time_label(asset.duration)).show(ui);
            }
        }).show(ui);
        inspector_card(|ui| {
            text("Source").font_size(13.).weight(650).color(TEXT).show(ui);
            text(if asset.path.is_some() { asset.source() } else { "Built-in sample" }).font_size(12.).color(MUTED)
                .ellipsis(true).show(ui);
            if asset.path.is_some()
                && button("Copy path").icon(&COPY).ghost().height(30.).show(ui).clicked()
            {
                self.effects.push_back(Effect::Copy(asset.source().to_owned()));
                self.notice = "Copied file path".into();
            }
        }).show(ui);
    }

    #[rustfmt::skip]
    #[component]
    fn stillroom_similar(&mut self, ui: &mut Ui<'_>, active: &Asset) {
        let mut target = None;
        inspector_card(|ui| {
            self.stillroom_swatches(ui, active);
            text("Closest palettes").font_size(13.).color(MUTED).show(ui);
            let mut related: Vec<_> = self.assets.iter().filter(|item| item.id != active.id)
                .map(|item| (active.similar(item), item)).collect();
            related.sort_unstable_by_key(|(distance, item)| (*distance, item.id));
            for pair in related[..related.len().min(4)].chunks(2) {
                row().key(pair[0].1.id).width_full().gap(8.).show(ui, |ui| {
                    for (_, item) in pair {
                        if button_base(item.title.as_str()).key(item.id).width(0.).grow(1.).height(64.).radius(8.)
                            .clip(true).show_children(ui, |ui| {
                            image(&item.thumbnail).size_full().cover(true).show(ui);
                        }).clicked()
                        {
                            target = Some(item.id);
                        }
                    }
                });
            }
        }).show(ui);
        if let Some(id) = target {
            if !self.filtered().iter().any(|asset| asset.id == id) {
                self.filter = Filter::All;
                self.query.clear();
            }
            self.select(id);
        }
    }

    #[rustfmt::skip]
    fn stillroom_swatches(&mut self, ui: &mut Ui<'_>, asset: &Asset) {
        row().width_full().gap(5.).show(ui, |ui| {
            for (index, &color) in asset.palette.iter().enumerate() {
                let label = hex(color);
                let rgb = u32::from_be_bytes([0, color[0], color[1], color[2]]);
                if button_base(format!("Copy {label}")).key(index).width(0.).grow(1.).height(28.)
                    .background(Color::Literal(rgb)).radius(7.).border(1., LINE).show(ui).clicked()
                {
                    self.effects.push_back(Effect::Copy(label.clone()));
                    self.notice = format!("Copied {label}");
                }
            }
        });
    }
}

#[rustfmt::skip]
fn inspector_card(content: impl FnOnce(&mut Ui<'_>)) -> impl Component<Response = ()> {
    component_view(move |ui| {
        column().width_full().padding(13.).gap(8.).show(ui, |ui| {
            let _ = glass_surface(ui, glass(0.83), RADIUS, 1.);
            content(ui);
        });
    })
}

fn hex([red, green, blue]: [u8; 3]) -> String {
    format!("#{red:02X}{green:02X}{blue:02X}")
}
