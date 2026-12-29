//! Arrowless AppKit host. It never opens a vault or starts authentication.
use super::*;
use objc2::runtime::AnyObject;

struct Monitors(Vec<Retained<AnyObject>>);
impl Drop for Monitors {
    fn drop(&mut self) {
        for monitor in &self.0 {
            // SAFETY: Tokens came from NSEvent and are removed on the main thread.
            unsafe { NSEvent::removeMonitor(monitor) };
        }
    }
}
pub(super) struct SurfaceIvars {
    controller: Weak<Controller>,
    anchor: RefCell<Option<Weak<NSStatusBarButton>>>,
    monitors: RefCell<Option<Monitors>>,
    hiding: Cell<bool>,
    #[cfg(feature = "native-ui-probe")]
    suppress_animation: Cell<bool>,
}
define_class!(
    // SAFETY: The panel, weak references and monitors stay on AppKit's main thread.
    #[unsafe(super = NSPanel)] #[thread_kind = MainThreadOnly] #[ivars = SurfaceIvars]
    pub(super) struct Surface;
    unsafe impl NSObjectProtocol for Surface {}
    impl Surface {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool { true }
        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main(&self) -> bool { false }
        #[unsafe(method(sendEvent:))]
        fn send_event(&self, event: &NSEvent) {
            // Tab from the explicit HOTP control must reach More even when the
            // system's keyboard navigation for buttons is disabled.
            let modifiers = event.modifierFlags();
            let shortcut_modifiers = NSEventModifierFlags::Command
                | NSEventModifierFlags::Option
                | NSEventModifierFlags::Control;
            if event.r#type() == NSEventType::KeyDown
                && !modifiers.intersects(shortcut_modifiers)
                && event.charactersIgnoringModifiers().is_some_and(|text| {
                    matches!(text.to_string().as_str(), "\t" | "\u{19}")
                })
                && let Some(controller) = self.ivars().controller.load()
                && controller.tab_from_generate(self, modifiers.contains(NSEventModifierFlags::Shift))
            {
                return;
            }
            // SAFETY: Unhandled events continue through this window's normal responder chain.
            unsafe { let _: () = msg_send![super(self), sendEvent: event]; }
        }
        #[unsafe(method(resignKeyWindow))]
        fn resign_key(&self) {
            // Save the editor selection before AppKit ends field editing.
            if !self.ivars().hiding.get()
                && let Some(controller) = self.ivars().controller.load() {
                controller.save_focus();
            }
            unsafe { let _: () = msg_send![super(self), resignKeyWindow]; }
        }
        #[unsafe(method(cancelOperation:))]
        fn cancel(&self, _: Option<&AnyObject>) { self.dismiss(); }
    }
);
impl Surface {
    pub(super) fn new(mtm: MainThreadMarker, controller: &Retained<Controller>) -> Retained<Self> {
        let allocated = Self::alloc(mtm).set_ivars(SurfaceIvars {
            controller: Weak::from_retained(controller),
            anchor: RefCell::new(None),
            monitors: RefCell::new(None),
            hiding: Cell::new(false),
            #[cfg(feature = "native-ui-probe")]
            suppress_animation: Cell::new(false),
        });
        // SAFETY: Native borderless panel initializer, retained by the UI host.
        let this: Retained<Self> = unsafe {
            msg_send![super(allocated), initWithContentRect: rect(0., 0., 380., 166.),
                styleMask: NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
                backing: NSBackingStoreType::Buffered, defer: false]
        };
        unsafe { this.setReleasedWhenClosed(false) };
        this.setTitle(&string("TopOTP"));
        this.setOpaque(false);
        this.setBackgroundColor(Some(&NSColor::clearColor()));
        this.setHasShadow(true);
        this.setHidesOnDeactivate(false);
        this.setFloatingPanel(true);
        this.setBecomesKeyOnlyIfNeeded(false);
        this.setLevel(NSStatusWindowLevel);
        this.setAnimationBehavior(NSWindowAnimationBehavior::None);
        this.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Transient
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        this.setContentViewController(Some(controller));
        this
    }
    fn anchor(&self) -> Option<Retained<NSStatusBarButton>> {
        self.ivars().anchor.borrow().as_ref().and_then(Weak::load)
    }
    fn anchor_frame(&self) -> Option<(NSRect, NSRect)> {
        let anchor = self.anchor()?;
        let window = anchor.window()?;
        let screen = window.screen()?;
        let icon = window.convertRectToScreen(anchor.convertRect_toView(anchor.bounds(), None));
        Some((icon, screen.visibleFrame()))
    }
    pub(super) fn available_height(&self) -> f64 {
        self.anchor_frame()
            .map_or(f64::INFINITY, |(icon, visible)| {
                (icon.origin.y - 4.).min(visible.origin.y + visible.size.height) - visible.origin.y
            })
    }
    pub(super) fn resize(&self, size: NSSize, animate: bool) {
        #[cfg(feature = "native-ui-probe")]
        let animate = animate && !self.ivars().suppress_animation.get();
        let origin = self
            .anchor_frame()
            .map_or(self.frame().origin, |(icon, visible)| {
                super::super::panel::origin_below_icon(icon, visible, size)
            });
        let frame = NSRect::new(origin, size);
        if self.frame() != frame {
            if animate
                && self.isVisible()
                && !NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
            {
                let changes = RcBlock::new(|context: std::ptr::NonNull<NSAnimationContext>| {
                    // SAFETY: AppKit supplies this live context synchronously.
                    unsafe { context.as_ref() }.setDuration(0.16);
                    self.animator().setFrame_display(frame, true);
                });
                NSAnimationContext::runAnimationGroup_completionHandler(&changes, None);
            } else {
                self.setFrame_display(frame, self.isVisible());
            }
            self.invalidateShadow();
        }
    }
    pub(super) fn set_anchor(&self, anchor: &NSStatusBarButton) -> bool {
        // SAFETY: The caller obtained a live status button on the main thread.
        let retained = unsafe { Retained::retain(anchor as *const _ as *mut NSStatusBarButton) }
            .expect("live status button");
        *self.ivars().anchor.borrow_mut() = Some(Weak::from_retained(&retained));
        self.anchor_frame().is_some()
    }
    pub(super) fn show_below(&self) -> bool {
        if self.anchor_frame().is_none() {
            return false;
        }
        if let Some(controller) = self.ivars().controller.load() {
            self.resize(controller.preferredContentSize(), false);
        }
        self.makeKeyAndOrderFront(None);
        self.start_monitors();
        true
    }
    pub(super) fn hide(&self) {
        if !self.isVisible() || self.ivars().hiding.replace(true) {
            return;
        }
        let controller = self.ivars().controller.load();
        if let Some(controller) = &controller {
            controller.save_focus();
        }
        let monitors = self.ivars().monitors.borrow_mut().take();
        drop(monitors);
        self.orderOut(None);
        if let Some(controller) = controller {
            if controller.ivars().hidden_at.get().is_none() {
                controller.ivars().hidden_at.set(Some(Instant::now()));
            }
            controller.clear_codes();
            controller.collapse_hidden();
            (controller.ivars().callback)(Action::Hidden);
        }
        self.ivars().hiding.set(false);
    }
    fn dismiss(&self) {
        if self.isVisible()
            && !self.ivars().hiding.get()
            && let Some(controller) = self.ivars().controller.load()
        {
            (controller.ivars().callback)(Action::Dismiss);
        }
    }
    fn is_anchor_event(&self, event: &NSEvent) -> bool {
        matches!(
            event.r#type(),
            NSEventType::LeftMouseDown
                | NSEventType::LeftMouseUp
                | NSEventType::RightMouseDown
                | NSEventType::RightMouseUp
                | NSEventType::OtherMouseDown
                | NSEventType::OtherMouseUp
        ) && self
            .anchor()
            .and_then(|anchor| anchor.window())
            .is_some_and(|window| window.windowNumber() == event.windowNumber())
    }
    fn start_monitors(&self) {
        if self.ivars().monitors.borrow().is_some() {
            return;
        }
        // Mouse-down only, while visible. No keyboard monitoring or permissions.
        let mask =
            NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown | NSEventMask::OtherMouseDown;
        // SAFETY: Retained only long enough to create weak callback references.
        let retained = unsafe { Retained::retain(self as *const _ as *mut Self) }.unwrap();
        let weak = Weak::from_retained(&retained);
        let local = RcBlock::new(move |event: std::ptr::NonNull<NSEvent>| {
            // SAFETY: AppKit supplies a live event for this synchronous callback.
            let event_ref = unsafe { event.as_ref() };
            if let Some(panel) = weak.load()
                && event_ref.windowNumber() != panel.windowNumber()
                && !panel.is_anchor_event(event_ref)
            {
                panel.dismiss();
            }
            // Forward the original event; clicking outside must still work.
            event.as_ptr()
        });
        let weak = Weak::from_retained(&retained);
        let global = RcBlock::new(move |_: std::ptr::NonNull<NSEvent>| {
            if let Some(panel) = weak.load() {
                panel.dismiss();
            }
        });
        // SAFETY: The local handler returns the same valid event pointer. NSEvent
        // dispatches both handlers on the main thread and retains their blocks.
        let tokens = unsafe {
            [
                NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &local),
                NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &global),
            ]
        }
        .into_iter()
        .flatten()
        .collect();
        *self.ivars().monitors.borrow_mut() = Some(Monitors(tokens));
    }
    #[cfg(feature = "native-ui-probe")]
    pub(super) fn monitor_count(&self) -> usize {
        self.ivars()
            .monitors
            .borrow()
            .as_ref()
            .map_or(0, |tokens| tokens.0.len())
    }
    #[cfg(feature = "native-ui-probe")]
    pub(super) fn suppress_animation(&self, value: bool) {
        self.ivars().suppress_animation.set(value);
    }
}
