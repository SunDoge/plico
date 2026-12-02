use super::{
    card::Card,
    windows::{panel_frame, rect},
};
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, msg_send, rc::Retained, sel,
};
use objc2_app_kit::{
    NSBackingStoreType, NSButton, NSColor, NSFloatingWindowLevel, NSImageView, NSPanel,
    NSTextField, NSView, NSVisualEffectMaterial, NSVisualEffectView, NSWindowStyleMask,
    NSWorkspace,
};
use objc2_foundation::{NSRect, NSString};

pub(super) struct Panel {
    window: Retained<NSPanel>,
    card: Retained<Card>,
    label: Retained<NSTextField>,
    close: Retained<NSButton>,
    back: Retained<NSView>,
    icon: Retained<NSImageView>,
    name: Retained<NSTextField>,
    hint: Retained<NSTextField>,
    position: Option<NSRect>,
}

impl Panel {
    pub(super) fn new(
        path: &str,
        name: &str,
        title: &str,
        locale: &str,
        mtm: MainThreadMarker,
    ) -> Self {
        let zero = rect(0., 0., 0., 0.);
        let window: Retained<NSPanel> = unsafe {
            msg_send![NSPanel::alloc(mtm), initWithContentRect: zero, styleMask: NSWindowStyleMask::NonactivatingPanel, backing: NSBackingStoreType::Buffered, defer: false]
        };
        unsafe {
            window.setReleasedWhenClosed(false);
        }
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
        window.setHasShadow(true);
        window.setLevel(NSFloatingWindowLevel);
        window.setHidesOnDeactivate(false);
        let effect = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(mtm), zero);
        effect.setMaterial(NSVisualEffectMaterial::Popover);
        effect.setWantsLayer(true);
        if let Some(layer) = effect.layer() {
            layer.setCornerRadius(16.);
            layer.setMasksToBounds(true);
        }
        window.setContentView(Some(&effect));
        let (text, bold, drag_hint) = crate::copy::guide_copy(locale, name, title);
        let text = NSString::from_str(&text);
        let label = NSTextField::wrappingLabelWithString(&text, mtm);
        let attributed = objc2_foundation::NSMutableAttributedString::initWithString(
            objc2_foundation::NSMutableAttributedString::alloc(),
            &text,
        );
        for (location, length) in bold {
            unsafe {
                attributed.addAttribute_value_range(
                    objc2_app_kit::NSFontAttributeName,
                    &objc2_app_kit::NSFont::boldSystemFontOfSize(13.),
                    objc2_foundation::NSRange::new(location, length),
                );
            }
        }
        label.setAttributedStringValue(&attributed);
        let card = Card::new(path, mtm);
        let close = unsafe {
            NSButton::buttonWithTitle_target_action(
                &NSString::from_str("×"),
                Some(&card),
                Some(sel!(plicoCloseGuide:)),
                mtm,
            )
        };
        close.setBordered(false);
        close.setToolTip(Some(&NSString::from_str("Close")));
        let back = NSView::initWithFrame(NSView::alloc(mtm), zero);
        back.setWantsLayer(true);
        if let Some(layer) = back.layer() {
            layer.setCornerRadius(10.);
            layer.setBackgroundColor(Some(
                &NSColor::controlBackgroundColor()
                    .colorWithAlphaComponent(0.65)
                    .CGColor(),
            ));
        }
        let icon = NSImageView::imageViewWithImage(
            &NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(path)),
            mtm,
        );
        let name = NSTextField::labelWithString(&NSString::from_str(name), mtm);
        let hint = NSTextField::labelWithString(&NSString::from_str(drag_hint), mtm);
        effect.addSubview(&label);
        effect.addSubview(&close);
        effect.addSubview(&back);
        effect.addSubview(&icon);
        effect.addSubview(&name);
        effect.addSubview(&hint);
        effect.addSubview(&card);
        Self {
            window,
            card,
            label,
            close,
            back,
            icon,
            name,
            hint,
            position: None,
        }
    }

    pub(super) fn closed(&self) -> bool {
        self.card.ivars().closed.get()
    }
    pub(super) fn dragging(&self) -> bool {
        self.card.ivars().dragging.get()
    }
    pub(super) fn hide(&self) {
        self.window.orderOut(None);
    }
    pub(super) fn place(&mut self, settings: NSRect, screen: NSRect) {
        let w = panel_frame(settings, screen, 0.).size.width;
        let text_w = (w - 48.).max(1.);
        self.label.setPreferredMaxLayoutWidth(text_w);
        let text_h = self.label.fittingSize().height.ceil();
        let h = 12. + text_h + 8. + 48. + 12.;
        let target = panel_frame(settings, screen, h);
        if self.position != Some(target) {
            self.label
                .setFrame(rect(12., h - 12. - text_h, text_w, text_h));
            self.close.setFrame(rect(w - 30., h - 28., 18., 18.));
            let card = rect(12., 12., w - 24., 48.);
            self.back.setFrame(card);
            self.card.setFrame(card);
            self.icon.setFrame(rect(20., 20., 32., 32.));
            self.name.setFrame(rect(60., 26., (w - 126.).max(1.), 20.));
            self.hint.setFrame(rect(w - 57., 18., 38., 16.));
            self.window.setFrame_display(target, true);
            self.position = Some(target);
        }
        if !self.window.isVisible() {
            self.window.orderFrontRegardless();
        }
    }
}
impl Drop for Panel {
    fn drop(&mut self) {
        self.window.close();
    }
}
