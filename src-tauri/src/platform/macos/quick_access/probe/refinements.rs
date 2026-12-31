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
    copies: Rc<RefCell<Vec<(String, CopyKind)>>>,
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
    copies: Rc<RefCell<Vec<(String, CopyKind)>>>,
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
            copied(
                &delayed.rows[0].account.id,
                CopyKind::Current,
                AfterCopy::KeepOpen,
            );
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
            *context.copies.borrow() == vec![(context.rows[0].account.id.clone(), expected)]
                && colored(&context.controller, 0, expected)
                && context.surface.isVisible()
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
                keyboard(reopened.clone());
            });
        });
    });
}

fn highlighted(controller: &Controller, index: usize) -> bool {
    controller.ivars().selected.get() == Some(index)
        && controller
            .ivars()
            .controls
            .borrow()
            .iter()
            .enumerate()
            .all(|(i, row)| row.background.selected() == (i == index))
}

fn post_key(context: &Context, character: char, key_code: u16, flags: NSEventModifierFlags) {
    let text = string(&character.to_string());
    let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
        NSEventType::KeyDown, NSPoint::new(0., 0.), flags, 0., context.surface.windowNumber(),
        None, &text, &text, false, key_code,
    ).unwrap();
    // Let AppKit fetch the event so currentEvent includes its real modifiers.
    NSApplication::sharedApplication(context.controller.mtm()).postEvent_atStart(&event, false);
}

fn keyboard(context: Rc<Context>) {
    hide();
    show(&context.anchor, context.rows.clone(), "keyboard-cases");
    context.copies.borrow_mut().clear();
    context.check(
        "openingHighlightsFirstResult",
        highlighted(&context.controller, 0),
    );
    let plain = NSEventModifierFlags::empty();
    post_key(&context, 'o', 31, plain);
    for _ in 0..context.rows.len() {
        post_key(&context, '\u{f701}', 125, NSEventModifierFlags::Function);
    }
    post_key(&context, '\u{f700}', 126, NSEventModifierFlags::Function);
    later(0.1, move || {
        let ivars = context.controller.ivars();
        let index = context.rows.len() - 2;
        let row_frame = ivars.controls.borrow()[index].background.frame();
        let viewport = ivars.scroll.get().unwrap().documentVisibleRect();
        context.check(
            "arrowsOnlySelectAndScrollToVisibleRow",
            highlighted(&context.controller, index)
                && row_frame.origin.y >= viewport.origin.y
                && row_frame.origin.y + row_frame.size.height
                    <= viewport.origin.y + viewport.size.height
                && ivars.search.get().unwrap().currentEditor().is_some()
                && context.copies.borrow().is_empty(),
        );
        let id = context.rows[index].account.id.clone();
        let mut reordered = context.rows.clone();
        reordered.swap(index, index - 1);
        update(reordered, "keyboard-cases");
        context.check(
            "liveReorderKeepsSelectedAccount",
            highlighted(&context.controller, index - 1),
        );
        post_key(&context, '\r', 36, plain);
        let context = context.clone();
        later(0.1, move || {
            context.check(
                "returnCopiesHighlightedAccountAndDismisses",
                *context.copies.borrow() == vec![(id.clone(), CopyKind::Current)]
                    && !context.surface.isVisible()
                    && context.surface.monitor_count() == 0
                    && context
                        .controller
                        .ivars()
                        .rows
                        .borrow()
                        .iter()
                        .all(|row| row.code.is_none() && row.next_code.is_none()),
            );
            show(&context.anchor, context.rows.clone(), "keyboard-cases");
            let search = context.controller.ivars().search.get().unwrap();
            context.check(
                "reopenAfterReturnRestoresSearchAndResetsSelection",
                highlighted(&context.controller, 0)
                    && search.currentEditor().is_some()
                    && search.stringValue().to_string() == "o",
            );
            context.controller.select(index);
            post_key(&context, '\u{7f}', 51, plain);
            let context = context.clone();
            later(0.1, move || single_match(context.clone()));
        });
    });
}

fn single_match(context: Rc<Context>) {
    let ivars = context.controller.ivars();
    context.check(
        "filterEditResetsHighlightEvenWithSameResults",
        highlighted(&context.controller, 0)
            && ivars.controls.borrow().len() == context.rows.len()
            && ivars.search.get().unwrap().stringValue().is_empty()
            && ivars.scroll.get().unwrap().contentView().bounds().origin.y == 0.,
    );
    post_key(&context, '5', 23, NSEventModifierFlags::empty());
    single_match_shortcut(context, 0);
}

fn single_match_shortcut(context: Rc<Context>, index: usize) {
    let shortcuts = [
        (
            '\r',
            36,
            NSEventModifierFlags::empty(),
            CopyKind::Current,
            "typingThenReturnCopiesSingleMatchAndDismisses",
        ),
        (
            '\r',
            36,
            NSEventModifierFlags::Shift,
            CopyKind::Next,
            "shiftReturnCopiesNextTotpAndDismisses",
        ),
        (
            '\u{3}',
            76,
            NSEventModifierFlags::NumericPad,
            CopyKind::Current,
            "numericEnterCopiesCurrentTotpAndDismisses",
        ),
    ];
    let Some(&(character, key, flags, kind, check)) = shortcuts.get(index) else {
        no_match(context);
        return;
    };
    context.copies.borrow_mut().clear();
    post_key(&context, character, key, flags);
    later(0.1, move || {
        context.check(
            check,
            !context.surface.isVisible()
                && *context.copies.borrow() == vec![(context.rows[4].account.id.clone(), kind)],
        );
        show(&context.anchor, context.rows.clone(), "keyboard-cases");
        single_match_shortcut(context.clone(), index + 1);
    });
}

fn no_match(context: Rc<Context>) {
    context.copies.borrow_mut().clear();
    let plain = NSEventModifierFlags::empty();
    post_key(&context, 'z', 6, plain);
    post_key(&context, '\r', 36, plain);
    post_key(&context, '\r', 36, NSEventModifierFlags::Shift);
    later(0.1, move || {
        let ivars = context.controller.ivars();
        context.check(
            "noMatchLeavesSearchEditableAndDoesNotCopy",
            context.surface.isVisible()
                && ivars.selected.get().is_none()
                && ivars.controls.borrow().is_empty()
                && ivars.search.get().unwrap().currentEditor().is_some()
                && context.copies.borrow().is_empty(),
        );
        hotp_keyboard(context.clone());
    });
}

fn hotp_keyboard(context: Rc<Context>) {
    context.copies.borrow_mut().clear();
    let mut hotp = context.rows[0].clone();
    hotp.account.kind = OtpKind::Hotp;
    hotp.account.next_counter = Some("1".into());
    hotp.remaining = None;
    hotp.next_code = None;
    let without_code = Row {
        code: None,
        ..hotp.clone()
    };
    show(&context.anchor, vec![without_code], "hotp-keyboard");
    let plain = NSEventModifierFlags::empty();
    post_key(&context, 's', 1, plain);
    post_key(&context, '\r', 36, plain);
    later(0.1, move || {
        context.check(
            "hotpCopyFailureLeavesPanelOpenWithError",
            *context.copies.borrow() == vec![(hotp.account.id.clone(), CopyKind::Current)]
                && context.surface.isVisible()
                && !context.controller.ivars().message.get().unwrap().isHidden(),
        );
        update(vec![hotp.clone()], "hotp-keyboard");
        verify_hotp_tab_order(context.clone(), hotp.clone());
    });
}

fn verify_hotp_tab_order(context: Rc<Context>, hotp: Row) {
    let search = context.controller.ivars().search.get().unwrap();
    let range = NSRange::new(0, 1);
    search.currentEditor().unwrap().setSelectedRange(range);
    let plain = NSEventModifierFlags::empty();
    post_key(&context, '\t', 48, plain);
    later(0.1, move || {
        let ivars = context.controller.ivars();
        let generate = ivars.controls.borrow()[0].next.clone().unwrap();
        context.check(
            "tabReachesGenerateHotp",
            is_focused(&context.surface, &generate),
        );
        hide();
        show(&context.anchor, vec![hotp.clone()], "hotp-keyboard");
        let search = ivars.search.get().unwrap();
        context.check(
            "reopenFromRowRestoresSearchFocusAndCaret",
            highlighted(&context.controller, 0)
                && search
                    .currentEditor()
                    .is_some_and(|editor| editor.selectedRange() == range),
        );
        post_key(&context, '\t', 48, plain);
        post_key(&context, '\t', 48, plain);
        let context = context.clone();
        let id = hotp.account.id.clone();
        later(0.1, move || {
            context.check(
                "secondTabReachesMoreFromHotp",
                is_focused(
                    &context.surface,
                    context.controller.ivars().more.get().unwrap(),
                ),
            );
            let search = context.controller.ivars().search.get().unwrap();
            context.surface.makeFirstResponder(Some(search));
            context.copies.borrow_mut().clear();
            post_key(&context, '\r', 36, NSEventModifierFlags::Shift);
            let (context, id) = (context.clone(), id.clone());
            later(0.1, move || {
                context.check(
                    "shiftReturnOnHotpCopiesLastCodeAndDismisses",
                    *context.copies.borrow() == vec![(id.clone(), CopyKind::Current)]
                        && !context.surface.isVisible(),
                );
                context.finish();
            });
        });
    });
}
