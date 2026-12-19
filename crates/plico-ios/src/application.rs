use super::*;
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::{ClassType, MainThreadOnly, define_class, msg_send, runtime::AnyObject, sel};
use objc2_foundation::{
    NSObject, NSObjectProtocol, NSRunLoop, NSRunLoopCommonModes, NSSet, NSString,
};
use objc2_quartz_core::CADisplayLink;
use objc2_ui_kit::*;
use std::{
    cell::{Cell, RefCell},
    sync::atomic::{AtomicBool, Ordering},
};

// UIKit may synchronously call the view during drawing. Keep the event inbox
// independent of the driver borrow, including during first responder changes.
thread_local! {
    static DRIVER: RefCell<Option<Box<dyn Driver>>> = RefCell::new(None);
    static EVENTS: RefCell<Vec<UiEvent>> = const { RefCell::new(Vec::new()) };
    static WINDOW: RefCell<Option<Retained<UIWindow>>> = const { RefCell::new(None) };
    static LINK: RefCell<Option<Retained<CADisplayLink>>> = const { RefCell::new(None) };
    static DEADLINE: Cell<Option<Instant>> = const { Cell::new(None) };
}

pub fn launch(driver: Box<dyn Driver>) -> ! {
    let mtm = MainThreadMarker::new().expect("UIKit main thread");
    DRIVER.set(Some(driver));
    let _ = Delegate::class();
    UIApplication::main(
        None,
        Some(&NSString::from_str("PlicoApplicationDelegate")),
        mtm,
    )
}

pub fn waker() -> WakeCallback {
    let pending = Arc::new(AtomicBool::new(false));
    Arc::new(move || {
        if pending.swap(true, Ordering::Relaxed) {
            return;
        }
        let token = pending.clone();
        DispatchQueue::main().exec_async(move || {
            token.store(false, Ordering::Relaxed);
            request();
        });
    })
}
fn request() {
    LINK.with_borrow(|link| {
        if let Some(link) = link {
            link.setPaused(false)
        }
    });
}
fn send(event: UiEvent) {
    EVENTS.with_borrow_mut(|events| events.push(event));
    request();
}
fn frame(link: &CADisplayLink) {
    link.setPaused(true);
    let next = DRIVER.with_borrow_mut(|driver| driver.as_mut()?.frame(EVENTS.take()));
    let previous = DEADLINE.replace(next);
    let Some(deadline) = next else { return };
    let delay = deadline.saturating_duration_since(Instant::now());
    if delay.is_zero() {
        request();
    } else if previous != next
        && let Ok(time) = DispatchTime::try_from(delay)
    {
        let _ = DispatchQueue::main().after(time, move || {
            if DEADLINE.get() == Some(deadline) {
                DEADLINE.set(None);
                request();
            }
        });
    }
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind=MainThreadOnly]
    #[name = "PlicoApplicationDelegate"]
    struct Delegate;
    unsafe impl NSObjectProtocol for Delegate {}
    unsafe impl UIApplicationDelegate for Delegate {}
    impl Delegate {
        #[unsafe(method(application:didFinishLaunchingWithOptions:))]
        fn launch(&self, _app: &UIApplication, _options: Option<&AnyObject>) -> bool {
            let mtm = self.mtm();
            #[allow(deprecated)]
            let bounds = UIScreen::mainScreen(mtm).bounds();
            // Single-window applications have no UIWindowScene in their launch options.
            #[allow(deprecated)]
            let window = UIWindow::initWithFrame(UIWindow::alloc(mtm), bounds);
            let controller = UIViewController::new(mtm);
            // SAFETY: Canvas inherits UIView's designated initializer.
            let view: Retained<Canvas> = unsafe { msg_send![Canvas::alloc(mtm),initWithFrame:bounds] };
            view.setMultipleTouchEnabled(true);
            let pinch = UIPinchGestureRecognizer::new(mtm);
            let rotate = UIRotationGestureRecognizer::new(mtm);
            // SAFETY: both selectors take a single recognizer and are registered on its owner.
            unsafe {
                pinch.addTarget_action(&view, sel!(pinch:));
                rotate.addTarget_action(&view, sel!(rotate:));
            }
            view.addGestureRecognizer(&pinch);
            view.addGestureRecognizer(&rotate);
            controller.setView(Some(&view));
            window.setRootViewController(Some(&controller));
            window.makeKeyAndVisible();
            WINDOW.set(Some(window));
            DRIVER.with_borrow_mut(|driver| driver.as_mut().unwrap().mount(view.into_super(), mtm));
            // SAFETY: the display link retains its target. tick: runs on the UIKit thread.
            unsafe {
                let link = CADisplayLink::displayLinkWithTarget_selector(self, sel!(tick:));
                link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes);
                LINK.set(Some(link));
            }
            true
        }
        #[unsafe(method(tick:))]
        fn tick(&self, link: &CADisplayLink) {
            frame(link);
        }
        #[unsafe(method(applicationDidBecomeActive:))]
        fn resume(&self, _app: &UIApplication) {
            send(UiEvent::AppLifecycle(AppLifecycleEvent::Resumed));
            send(UiEvent::Focus(true));
        }
        #[unsafe(method(applicationWillResignActive:))]
        fn suspend(&self, _app: &UIApplication) {
            send(UiEvent::Focus(false));
            send(UiEvent::AppLifecycle(AppLifecycleEvent::Suspended));
            // The system may stop display ticks immediately after this method.
            let link = LINK.with_borrow(Clone::clone);
            if let Some(link) = link {
                frame(&link);
            }
        }
        #[unsafe(method(applicationDidReceiveMemoryWarning:))]
        fn warning(&self, _app: &UIApplication) {
            send(UiEvent::AppLifecycle(AppLifecycleEvent::MemoryWarning));
        }
    }
);

define_class!(
    #[unsafe(super(UIView))]
    #[thread_kind=MainThreadOnly]
    #[name = "PlicoSurfaceView"]
    struct Canvas;
    impl Canvas {
        #[unsafe(method(layoutSubviews))]
        fn layout(&self) {
            // SAFETY: forwards the UIView override before reading the new metrics.
            unsafe {
                let _: () = msg_send![super(self), layoutSubviews];
            }
            request();
        }
        #[unsafe(method(touchesBegan:withEvent:))]
        fn down(&self, touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.contacts(touches, PointerPhase::Down);
        }
        #[unsafe(method(touchesMoved:withEvent:))]
        fn moved(&self, touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.contacts(touches, PointerPhase::Move);
        }
        #[unsafe(method(touchesEnded:withEvent:))]
        fn up(&self, touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.contacts(touches, PointerPhase::Up);
        }
        #[unsafe(method(touchesCancelled:withEvent:))]
        fn cancel(&self, touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.contacts(touches, PointerPhase::Cancel);
        }
        #[unsafe(method(pinch:))]
        fn pinch(&self, g: &UIPinchGestureRecognizer) {
            let delta = g.scale() - 1.;
            g.setScale(1.);
            send(UiEvent::Gesture(GestureEvent::Pinch {
                position: None,
                delta,
                phase: phase(g.state()),
            }));
        }
        #[unsafe(method(rotate:))]
        fn rotate(&self, g: &UIRotationGestureRecognizer) {
            let delta = -g.rotation().to_degrees();
            g.setRotation(0.);
            send(UiEvent::Gesture(GestureEvent::Rotation {
                position: None,
                delta,
                phase: phase(g.state()),
            }));
        }
    }
);
fn phase(state: UIGestureRecognizerState) -> GesturePhase {
    match state {
        UIGestureRecognizerState::Began => GesturePhase::Started,
        UIGestureRecognizerState::Changed => GesturePhase::Changed,
        UIGestureRecognizerState::Ended => GesturePhase::Ended,
        _ => GesturePhase::Cancelled,
    }
}
impl Canvas {
    fn contacts(&self, touches: &NSSet<UITouch>, phase: PointerPhase) {
        for touch in touches.allObjects().to_vec() {
            let point = touch.locationInView(Some(self));
            let max = touch.maximumPossibleForce();
            send(UiEvent::Pointer(PointerEvent {
                phase,
                position: Point {
                    x: point.x,
                    y: point.y,
                },
                button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
                    .then_some(PointerButton::Primary),
                buttons: u32::from(matches!(phase, PointerPhase::Down | PointerPhase::Move)),
                modifiers: Default::default(),
                properties: PointerProperties {
                    id: touch_id(Retained::as_ptr(&touch) as usize),
                    pointer_type: PointerType::Touch,
                    pressure: (max > 0.).then(|| touch.force() / max),
                    ..Default::default()
                },
            }));
        }
    }
}
