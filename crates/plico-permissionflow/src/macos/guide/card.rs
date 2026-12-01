use super::windows::rect;
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, ProtocolObject},
};
use objc2_app_kit::{
    NSCursor, NSDragOperation, NSDraggingContext, NSDraggingItem, NSDraggingSession,
    NSDraggingSource, NSEvent, NSImage, NSPasteboardItem, NSView, NSWorkspace,
};
use objc2_foundation::{NSArray, NSObjectProtocol, NSString, NSURL};
use std::cell::Cell;

pub(super) struct State {
    path: Retained<NSString>,
    pub dragging: Cell<bool>,
    pub closed: Cell<bool>,
    origin: Cell<objc2_foundation::NSPoint>,
}

define_class!(
    #[unsafe(super = NSView)]
    #[thread_kind = MainThreadOnly]
    #[ivars = State]
    #[name = "PlicoPermissionDragView"]
    pub(super) struct Card;
    unsafe impl NSObjectProtocol for Card {}
    unsafe impl NSDraggingSource for Card {
        #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
        fn operation_mask(&self, _: &NSDraggingSession, _: NSDraggingContext) -> NSDragOperation { NSDragOperation::Copy }
        #[unsafe(method(draggingSession:endedAtPoint:operation:))]
        fn drag_ended(&self, _: &NSDraggingSession, _: objc2_foundation::NSPoint, _: NSDragOperation) {
            self.ivars().dragging.set(false);
            if let Some(win) = self.window() { win.setAlphaValue(1.); }
        }
    }
    impl Card {
        #[unsafe(method(resetCursorRects))]
        fn cursors(&self) { self.addCursorRect_cursor(self.bounds(), &NSCursor::openHandCursor()); }
        #[unsafe(method(plicoCloseGuide:))]
        fn close_guide(&self, _: &AnyObject) { self.ivars().closed.set(true); }
        #[unsafe(method(mouseDown:))]
        fn down(&self,event:&NSEvent) { self.ivars().origin.set(event.locationInWindow()); }
        #[unsafe(method(mouseDragged:))]
        fn drag(&self,event:&NSEvent) {
            let origin = self.ivars().origin.get();
            let at = event.locationInWindow();
            if (origin.x-at.x).hypot(origin.y-at.y) <= 4. || self.ivars().dragging.replace(true) { return; }
            let path = &self.ivars().path;
            let paste = NSPasteboardItem::new();
            let url = NSURL::fileURLWithPath(path);
            if let Some(url) = url.absoluteString() {
                for ty in ["public.file-url","public.url","com.apple.pasteboard.promised-file-url"] { paste.setString_forType(&url,&NSString::from_str(ty)); }
            }
            let names = NSArray::from_slice(&[&**path]);
            unsafe { paste.setPropertyList_forType(&names,&NSString::from_str("NSFilenamesPboardType")); }
            paste.setString_forType(path,&NSString::from_str("public.utf8-plain-text"));
            let item = NSDraggingItem::initWithPasteboardWriter(NSDraggingItem::alloc(), ProtocolObject::from_ref(&*paste));
            let image: Retained<NSImage> = NSWorkspace::sharedWorkspace().iconForFile(path);
            let pt = self.convertPoint_fromView(event.locationInWindow(), None);
            unsafe { item.setDraggingFrame_contents(rect(pt.x-28.,pt.y-28.,56.,56.),Some(&image)); }
            let _session = self.beginDraggingSessionWithItems_event_source(&NSArray::from_slice(&[&*item]), event, ProtocolObject::from_ref(self));
            if let Some(win) = self.window() { win.setAlphaValue(0.); }
        }
    }
);
impl Card {
    pub(super) fn new(path: &str, mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(State {
            path: NSString::from_str(path),
            dragging: Cell::new(false),
            closed: Cell::new(false),
            origin: Cell::default(),
        });
        unsafe { msg_send![super(this), initWithFrame: rect(0.,0.,0.,0.)] }
    }
}
