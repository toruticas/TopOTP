//! Native row background. Pointer motion changes presentation only.
use super::*;
use objc2::AnyThread;

#[derive(Default)]
pub(super) struct RowIvars {
    hovered: Cell<bool>,
    selected: Cell<bool>,
}
define_class!(
    // SAFETY: The row and its tracking area stay in the main-thread view tree.
    #[unsafe(super = NSView)] #[thread_kind = MainThreadOnly] #[ivars = RowIvars]
    pub(super) struct RowView;
    impl RowView {
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool { true }
        #[unsafe(method(mouseEntered:))]
        fn entered(&self, _: &NSEvent) { self.set_hovered(true); }
        #[unsafe(method(mouseExited:))]
        fn exited(&self, _: &NSEvent) { self.set_hovered(false); }
        #[unsafe(method(drawRect:))]
        fn draw(&self, dirty: NSRect) {
            // SAFETY: AppKit invokes drawing with the current graphics context.
            unsafe { let _: () = msg_send![super(self), drawRect: dirty]; }
            let selected = self.ivars().selected.get();
            if selected || self.ivars().hovered.get() {
                let outline = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
                    rect(1., 1., self.bounds().size.width - 2., self.bounds().size.height - 2.), 8., 8.
                );
                NSColor::unemphasizedSelectedContentBackgroundColor().setFill();
                outline.fill();
                if selected {
                    NSColor::keyboardFocusIndicatorColor().setStroke();
                    outline.setLineWidth(2.);
                    outline.stroke();
                }
            }
        }
    }
);
impl RowView {
    pub(super) fn new(mtm: MainThreadMarker, frame: NSRect) -> Retained<Self> {
        let allocated = Self::alloc(mtm).set_ivars(RowIvars::default());
        // SAFETY: Normal NSView initializer, with main-thread lifetime.
        let this: Retained<Self> = unsafe { msg_send![super(allocated), initWithFrame: frame] };
        // SAFETY: The view owns the area; its unretained owner is this same view.
        // InVisibleRect keeps tracking inside the scroll viewport as it moves.
        let tracking = unsafe {
            NSTrackingArea::initWithRect_options_owner_userInfo(
                NSTrackingArea::alloc(),
                this.bounds(),
                NSTrackingAreaOptions::MouseEnteredAndExited
                    | NSTrackingAreaOptions::ActiveInKeyWindow
                    | NSTrackingAreaOptions::InVisibleRect,
                Some(&this),
                None,
            )
        };
        this.addTrackingArea(&tracking);
        this
    }
    pub(super) fn set_hovered(&self, value: bool) {
        if self.ivars().hovered.replace(value) != value {
            self.setNeedsDisplay(true);
        }
    }
    pub(super) fn set_selected(&self, value: bool) {
        if self.ivars().selected.replace(value) != value {
            self.setNeedsDisplay(true);
        }
    }
    #[cfg(feature = "native-ui-probe")]
    pub(super) fn hovered(&self) -> bool {
        self.ivars().hovered.get()
    }
    #[cfg(feature = "native-ui-probe")]
    pub(super) fn selected(&self) -> bool {
        self.ivars().selected.get()
    }
}

define_class!(
    // SAFETY: Styling preserves NSButton target/action and accessibility behavior.
    #[unsafe(super = NSButton)] #[thread_kind = MainThreadOnly]
    struct LockButton;
    impl LockButton {
        #[unsafe(method(drawRect:))]
        fn draw(&self, dirty: NSRect) {
            NSColor::quaternaryLabelColor().setFill();
            NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(self.bounds(), 6., 6.).fill();
            // SAFETY: AppKit owns the current drawing context and button contents.
            unsafe { let _: () = msg_send![super(self), drawRect: dirty]; }
        }
    }
);
pub(super) fn lock_button(mtm: MainThreadMarker, target: &Controller) -> Retained<NSButton> {
    // SAFETY: Main-thread initializer and a target retained by the view controller.
    let button: Retained<LockButton> =
        unsafe { msg_send![LockButton::alloc(mtm), initWithFrame: rect(0., 0., 100., 24.)] };
    button.setTitle(&string("Bloquear"));
    unsafe {
        button.setTarget(Some(target));
        button.setAction(Some(sel!(lockVault:)));
    }
    Retained::into_super(button)
}
