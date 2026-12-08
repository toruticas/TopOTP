//! Owned AppKit event/animation coverage; no core, Keychain or real clipboard.
use super::*;
use objc2::ClassType;
use std::path::PathBuf;

struct Context {
    controller: Retained<Controller>,
    surface: Retained<Surface>,
    anchor: Retained<NSStatusBarButton>,
    rows: Vec<Row>,
    report: Rc<RefCell<serde_json::Value>>,
    copies: Rc<RefCell<Vec<CopyKind>>>,
    output: PathBuf,
}
impl Context {
    fn check(&self, name: &str, passed: bool) {
        self.report.borrow_mut()[name] = passed.into();
    }
    fn finish(&self) {
        std::fs::write(
            self.output.join("native-probe.json"),
            serde_json::to_vec_pretty(&*self.report.borrow()).unwrap(),
        )
        .unwrap();
        println!("{}", self.report.borrow());
        NSApplication::sharedApplication(self.controller.mtm()).terminate(None);
    }
}
pub(super) fn run(
    controller: Retained<Controller>,
    surface: Retained<Surface>,
    anchor: Retained<NSStatusBarButton>,
    rows: Vec<Row>,
    report: Rc<RefCell<serde_json::Value>>,
    copies: Rc<RefCell<Vec<CopyKind>>>,
    output: PathBuf,
) {
    let context = Rc::new(Context {
        controller,
        surface,
        anchor,
        rows,
        report,
        copies,
        output,
    });
    let mtm = context.controller.mtm();
    let root = context.controller.view();
    let native = if objc2::available!(macos = 26.0) {
        root.clone()
            .downcast::<NSGlassEffectView>()
            .is_ok_and(|glass| {
                glass.style() == NSGlassEffectViewStyle::Regular
                    && glass.tintColor().is_none()
                    && glass.appearance().is_none()
                    && glass.contentView().is_some_and(|view| {
                        view.isEqual(Some(context.controller.ivars().content.get().unwrap()))
                    })
            })
    } else {
        root.isKindOfClass(NSVisualEffectView::class())
    };
    context.check("semanticSystemBackgroundWithoutTint", native);
    let content = NSView::initWithFrame(NSView::alloc(mtm), rect(0., 0., 380., 100.));
    let fallback = appearance::legacy_background(mtm, &content)
        .downcast::<NSVisualEffectView>()
        .unwrap();
    context.check(
        "legacyPopoverMaterialWithoutAppearanceOverride",
        fallback.material() == NSVisualEffectMaterial::Popover
            && fallback.blendingMode() == NSVisualEffectBlendingMode::BehindWindow
            && fallback.state() == NSVisualEffectState::FollowsWindowActiveState
            && fallback.appearance().is_none(),
    );
    show(
        &context.anchor,
        vec![context.rows[0].clone()],
        "modifier-cases",
    );
    click_case(context, 0);
}
fn click_case(context: Rc<Context>, index: usize) {
    let cases = [
        (
            NSEventModifierFlags::empty(),
            CopyKind::Current,
            true,
            "plainClickCopiesCurrentGreen",
        ),
        (
            NSEventModifierFlags::Command,
            CopyKind::Next,
            false,
            "commandClickCopiesNextYellow",
        ),
        (
            NSEventModifierFlags::Shift,
            CopyKind::Next,
            true,
            "shiftClickCopiesNextYellow",
        ),
        (
            NSEventModifierFlags::Command | NSEventModifierFlags::Shift,
            CopyKind::Next,
            false,
            "commandShiftClickCopiesNextYellow",
        ),
        (
            NSEventModifierFlags::Option,
            CopyKind::Current,
            false,
            "optionAloneKeepsCurrentGreen",
        ),
        (
            NSEventModifierFlags::Command,
            CopyKind::Next,
            true,
            "nameAndTokenBothSupportModifiers",
        ),
    ];
    let Some(&(flags, expected, name, check)) = cases.get(index) else {
        capture(&context.controller, "native-probe-next-copied.png");
        let delayed = context.clone();
        later(0.25, move || {
            copied(&delayed.rows[0].account.id, CopyKind::Current);
            delayed.check(
                "currentCopyReplacesYellowWithGreen",
                green(&delayed.controller, 0),
            );
        });
        let guarded = context.clone();
        later(2.1, move || {
            guarded.check(
                "olderYellowTimerPreservesNewGreen",
                green(&guarded.controller, 0),
            )
        });
        later(2.5, move || {
            context.check(
                "yellowAndGreenReturnToNormal",
                context.controller.ivars().controls.borrow()[0]
                    .name
                    .contentTintColor()
                    .is_none()
                    && context.controller.ivars().controls.borrow()[0]
                        .code
                        .contentTintColor()
                        .is_none(),
            );
            animate(context.clone());
        });
        return;
    };
    context.copies.borrow_mut().clear();
    let button = {
        let controls = context.controller.ivars().controls.borrow();
        if name {
            controls[0].name.clone()
        } else {
            controls[0].code.clone()
        }
    };
    let window = button.window().unwrap();
    let bounds = button.bounds();
    let point = button.convertPoint_toView(
        NSPoint::new(bounds.size.width / 2., bounds.size.height / 2.),
        None,
    );
    let app = NSApplication::sharedApplication(context.controller.mtm());
    for event_type in [NSEventType::LeftMouseDown, NSEventType::LeftMouseUp] {
        let mouse = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            event_type, point, flags, 0., window.windowNumber(), None, 0, 1, 1.,
        ).unwrap();
        app.postEvent_atStart(&mouse, false);
    }
    later(0.12, move || {
        context.check(
            check,
            *context.copies.borrow() == vec![expected]
                && colored(&context.controller, 0, expected)
                && context.controller.ivars().message.get().unwrap().isHidden(),
        );
        click_case(context.clone(), index + 1);
    });
}
fn animate(context: Rc<Context>) {
    context.surface.suppress_animation(false);
    let start = context.surface.frame();
    context.controller.toggle_more();
    let motion_reduced = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion();
    let during = context.clone();
    later(0.035, move || {
        let height = during.surface.frame().size.height;
        during.check(
            "accordionAnimatesOrRespectsReducedMotion",
            if motion_reduced {
                height == 312.
            } else {
                height > start.size.height && height < 312.
            },
        );
    });
    later(0.25, move || {
        let frame = context.surface.frame();
        context.check(
            "animatedExpansionEndsAnchored",
            frame.size.height == 312.
                && (frame.origin.y + frame.size.height - start.origin.y - start.size.height).abs()
                    < 0.5,
        );
        capture(&context.controller, "native-probe-glass-expanded.png");
        show(&context.anchor, context.rows.clone(), "large-expansion");
        context.controller.toggle_more();
        let expanded = context.clone();
        later(0.25, move || {
            let expected = 600_f64.min(expanded.surface.available_height());
            expanded.check(
                "moreAddsHeightBeyondListMaximum",
                expanded.surface.frame().size.height == expected
                    && expanded
                        .controller
                        .ivars()
                        .scroll
                        .get()
                        .unwrap()
                        .contentView()
                        .bounds()
                        .size
                        .height
                        == expected - 268.,
            );
            capture(
                &expanded.controller,
                "native-probe-glass-large-expanded.png",
            );
            hide();
            show(&expanded.anchor, expanded.rows.clone(), "large-expansion");
            expanded.check(
                "everyReopenStartsMoreCollapsed",
                !expanded.controller.ivars().expanded.get()
                    && expanded.surface.frame().size.height == 480.,
            );
            expanded.controller.toggle_more();
            hide();
            show(&expanded.anchor, expanded.rows.clone(), "large-expansion");
            let reopened = expanded.clone();
            later(0.3, move || {
                reopened.check(
                    "hiddenAnimationCannotReexpandReopenedPanel",
                    reopened.surface.isVisible()
                        && !reopened.controller.ivars().expanded.get()
                        && reopened.surface.frame().size.height == 480.,
                );
                capture(&reopened.controller, "native-probe-glass-reopened.png");
                reopened.finish();
            });
        });
    });
}
