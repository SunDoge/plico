use super::ReaderState;
use plico_tree::{NodeId, Size, Tree, prelude::*};

pub const TREE_REVISION: u32 = super::REVISION + cfg!(feature = "reader-service-revised") as u32;

#[path = "tree/wire.rs"]
mod wire;
#[cfg(all(
    feature = "tree-patch",
    any(target_arch = "wasm32", feature = "wasm-host")
))]
pub use wire::patch;
pub use wire::{Action, Node};
#[cfg(feature = "wasm-host")]
pub use wire::{replay, validate};

#[cfg(any(target_arch = "wasm32", feature = "wasm-host"))]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
pub struct Input {
    pub reader: ReaderState,
    pub selected: bool,
    pub clicks: Vec<Action>,
    #[cfg(feature = "reader-service")]
    pub analysis: super::service::Snapshot,
}

#[cfg(any(target_arch = "wasm32", feature = "wasm-host"))]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
pub struct Output {
    pub revision: u32,
    pub selected: bool,
    pub nodes: Vec<Node>,
    #[cfg(feature = "reader-service")]
    pub commands: Vec<super::service::Command>,
}

#[derive(Default)]
pub struct Targets {
    mark: Option<NodeId>,
    #[cfg(feature = "reader-service")]
    analyze: Option<NodeId>,
}

impl Targets {
    fn node(&self, action: Action) -> Option<NodeId> {
        match action {
            Action::Mark => self.mark,
            #[cfg(feature = "reader-service")]
            Action::Analyze => self.analyze,
        }
    }

    fn action(&self, node: NodeId) -> Option<Action> {
        if self.mark == Some(node) {
            return Some(Action::Mark);
        }
        #[cfg(feature = "reader-service")]
        if self.analyze == Some(node) {
            return Some(Action::Analyze);
        }
        None
    }
}

pub fn show(
    ui: &mut Ui<'_>,
    state: ReaderState,
    selected: &mut bool,
    #[cfg(feature = "reader-service")] services: &mut super::service::ReaderServices,
) -> Targets {
    let marker = if TREE_REVISION % 2 == 0 {
        0xcc2233
    } else {
        0x22cc55
    };
    let mark = row()
        .gap(8.)
        .height(32.)
        .align(Align::Center)
        .show(ui, |ui| {
            column()
                .size(32., 32.)
                .background(Color::Literal(marker))
                .show(ui, |_| {});
            #[cfg(feature = "reader-service")]
            text_fmt(format_args!("Page {} · zoom {}%", state.page, state.zoom)).show(ui);
            #[cfg(not(feature = "reader-service"))]
            text_fmt(format_args!(
                "Page {} · zoom {}% · OCR {}%",
                state.page, state.zoom, state.progress
            ))
            .show(ui);
            let (mark, response) = button(if *selected { "Marked" } else { "Mark" }).show_id(ui);
            if response.clicked() {
                *selected = !*selected;
            }
            mark
        })
        .inner;
    #[cfg(feature = "reader-service")]
    let analyze = row()
        .gap(8.)
        .align(Align::Center)
        .show(ui, |ui| super::service::show(ui, state.image, services))
        .inner;
    column()
        .position(Position::Relative)
        .size(376., 480.)
        .show(ui, |ui| {
            for index in 0..state.regions {
                column()
                    .key(index)
                    .absolute((index * 47 % 320) as f32, (index * 59 % 450) as f32)
                    .size(24., 14.)
                    .border(1., Color::Literal(0x2c83e4))
                    .show(ui, |_| {});
            }
        });
    Targets {
        mark: Some(mark),
        #[cfg(feature = "reader-service")]
        analyze: Some(analyze),
    }
}

#[derive(Default)]
pub struct ReaderTree {
    pub tree: Tree,
    targets: Targets,
}

impl ReaderTree {
    pub fn declare(
        &mut self,
        state: ReaderState,
        selected: &mut bool,
        clicks: &[Action],
        #[cfg(feature = "reader-service")] services: &mut super::service::ReaderServices,
    ) {
        if self.targets.mark.is_none() {
            self.tree.set_viewport(Size::new(420., 570.));
            if !clicks.is_empty() {
                self.targets = self.show(
                    state,
                    selected,
                    #[cfg(feature = "reader-service")]
                    services,
                );
            }
        }
        for &action in clicks {
            if let Some(node) = self.targets.node(action) {
                self.tree.activate(node);
                self.targets = self.show(
                    state,
                    selected,
                    #[cfg(feature = "reader-service")]
                    services,
                );
            }
        }
        self.targets = self.show(
            state,
            selected,
            #[cfg(feature = "reader-service")]
            services,
        );
    }

    fn show(
        &mut self,
        state: ReaderState,
        selected: &mut bool,
        #[cfg(feature = "reader-service")] services: &mut super::service::ReaderServices,
    ) -> Targets {
        let mut targets = Targets::default();
        self.tree.declare(|ui| {
            targets = show(
                ui,
                state,
                selected,
                #[cfg(feature = "reader-service")]
                services,
            );
        });
        targets
    }

    pub fn snapshot(&mut self) -> Vec<Node> {
        wire::capture(&mut self.tree, &self.targets)
    }
}

#[cfg(target_arch = "wasm32")]
pub fn update(tree: &mut ReaderTree, input: &ArchivedInput) -> Output {
    let mut selected = input.selected;
    let clicks = rkyv::deserialize::<Vec<Action>, rkyv::rancor::Error>(&input.clicks).unwrap();
    #[cfg(feature = "reader-service")]
    let mut services = super::service::ReaderServices::new(
        rkyv::deserialize::<_, rkyv::rancor::Error>(&input.analysis).unwrap(),
    );
    tree.declare(
        rkyv::deserialize::<_, rkyv::rancor::Error>(&input.reader).unwrap(),
        &mut selected,
        &clicks,
        #[cfg(feature = "reader-service")]
        &mut services,
    );
    Output {
        revision: TREE_REVISION,
        nodes: tree.snapshot(),
        selected,
        #[cfg(feature = "reader-service")]
        commands: services.take_commands(),
    }
}
