//! Native presentation only. AppKit objects never leave the main thread.
use crate::domain::account::{AccountSummary, OtpKind};
use block2::RcBlock;
use objc2::{
    DefinedClass, MainThreadOnly, define_class, msg_send,
    rc::{Retained, Weak},
    runtime::{ProtocolObject, Sel},
    sel,
};
use objc2_app_kit::*;
use objc2_foundation::{
    MainThreadMarker, NSDictionary, NSNotification, NSNumber, NSObjectProtocol, NSPoint, NSRange,
    NSRect, NSRunLoop, NSRunLoopCommonModes, NSSize, NSString, NSTimer,
};
use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};
mod appearance;
mod controls;
mod layout;
mod surface;
use controls::{RowView, lock_button};
use surface::Surface;

#[derive(Clone)]
pub struct Row {
    pub account: AccountSummary,
    pub code: Option<String>,
    pub next_code: Option<String>,
    pub remaining: Option<u64>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    Lock,
    NewAccount,
    Scan,
    Import,
    Export,
    Settings,
    Quit,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyKind {
    Current,
    Next,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AfterCopy {
    KeepOpen,
    Dismiss,
}
pub enum Action {
    Hidden,
    Dismiss,
    Interact,
    Copy(String, CopyKind, AfterCopy),
    Next(String),
    Menu(MenuAction),
}
type Callback = Rc<dyn Fn(Action)>;
enum RowAction {
    Copy(CopyKind, AfterCopy),
    GenerateHotp,
}
#[derive(Clone)]
enum Focus {
    Search,
    More,
    Lock,
    Settings,
    Action(isize),
}
struct RowControls {
    id: String,
    background: Retained<RowView>,
    name: Retained<NSButton>,
    code: Retained<NSButton>,
    remaining: Retained<NSTextField>,
    next: Option<Retained<NSButton>>,
}
fn copy_color(kind: CopyKind, secondary: bool) -> Retained<NSColor> {
    let green = match kind {
        CopyKind::Current => NSColor::systemGreenColor(),
        CopyKind::Next => NSColor::systemYellowColor(),
    };
    // Blend toward the semantic background as well as lowering opacity: some
    // native button styles emphasize their tint, so alpha alone is too vivid.
    green
        .blendedColorWithFraction_ofColor(0.25, &NSColor::controlBackgroundColor())
        .unwrap_or(green)
        .colorWithAlphaComponent(if secondary { 0.50 } else { 0.78 })
}
impl RowControls {
    fn set_copied(&self, copied: Option<CopyKind>) {
        let primary = copied.map(|kind| copy_color(kind, false));
        let secondary = if let Some(kind) = copied {
            copy_color(kind, true)
        } else {
            NSColor::secondaryLabelColor()
        };
        self.name.setContentTintColor(primary.as_deref());
        self.code.setContentTintColor(primary.as_deref());
        self.remaining.setTextColor(Some(&secondary));
        if let Some(next) = &self.next {
            next.setContentTintColor(primary.as_deref());
        }
    }
}
struct Ivars {
    callback: Callback,
    surface: OnceCell<Weak<Surface>>,
    content: OnceCell<Retained<NSView>>,
    title: OnceCell<Retained<NSTextField>>,
    lock: OnceCell<Retained<NSButton>>,
    search: OnceCell<Retained<NSSearchField>>,
    more: OnceCell<Retained<NSButton>>,
    actions: OnceCell<Vec<Retained<NSButton>>>,
    action_group: OnceCell<Retained<NSView>>,
    settings: OnceCell<Retained<NSButton>>,
    section_separator: OnceCell<Retained<NSBox>>,
    expanded: Cell<bool>,
    animate_layout: Cell<bool>,
    scroll: OnceCell<Retained<NSScrollView>>,
    document: OnceCell<Retained<NSView>>,
    message: OnceCell<Retained<NSTextField>>,
    notice: RefCell<Option<(String, Instant)>>,
    copied: RefCell<Option<(String, CopyKind, Instant)>>,
    rows: RefCell<Vec<Row>>,
    controls: RefCell<Vec<RowControls>>,
    selected: Cell<Option<usize>>,
    hidden_at: Cell<Option<Instant>>,
    epoch: RefCell<String>,
    focused: RefCell<Focus>,
    search_selection: Cell<NSRange>,
    rendered_query: RefCell<String>,
}
define_class!(
    // SAFETY: NSView has no extra subclass invariants; AppKit owns the view tree.
    #[unsafe(super = NSView)] #[thread_kind = MainThreadOnly]
    struct FlippedView;
    impl FlippedView { #[unsafe(method(isFlipped))] fn flipped(&self) -> bool { true } }
);
define_class!(
    // SAFETY: Responder changes are confined to the main thread.
    #[unsafe(super = NSView)] #[thread_kind = MainThreadOnly]
    struct ContainerView;
    impl ContainerView {
        #[unsafe(method(performKeyEquivalent:))]
        fn equivalent(&self, event: &NSEvent) -> bool {
            if event.modifierFlags().contains(NSEventModifierFlags::Command)
                && event.charactersIgnoringModifiers().is_some_and(|text| text.to_string().eq_ignore_ascii_case("f")) {
                if let (Some(window), Some(search)) = (self.window(), self.viewWithTag(42)) {
                    window.makeFirstResponder(Some(&search));
                }
                true
            } else { unsafe { msg_send![super(self), performKeyEquivalent: event] } }
        }
    }
);
define_class!(
    // SAFETY: The retained panel owns the controller and its control targets.
    #[unsafe(super = NSViewController)] #[thread_kind = MainThreadOnly] #[ivars = Ivars]
    struct Controller;
    unsafe impl NSObjectProtocol for Controller {}
    unsafe impl NSTextFieldDelegate for Controller {}
    unsafe impl NSSearchFieldDelegate for Controller {}
    unsafe impl NSControlTextEditingDelegate for Controller {
        #[unsafe(method(controlTextDidChange:))]
        fn search_edited(&self, _: &NSNotification) {
            // The search field's action can arrive after the next key event.
            self.refresh_search();
        }
        #[unsafe(method(control:textShouldEndEditing:))]
        fn search_will_end_editing(&self, _: &NSControl, editor: &NSText) -> bool {
            self.ivars().search_selection.set(editor.selectedRange());
            true
        }
        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn command(&self, _: &NSControl, editor: &NSTextView, command: Sel) -> bool {
            if NSTextInputClient::hasMarkedText(editor) {
                return false.into();
            }
            if command == sel!(cancelOperation:) {
                (self.ivars().callback)(Action::Dismiss);
                return true.into();
            }
            if command == sel!(moveDown:) || command == sel!(moveUp:) {
                self.move_selection(if command == sel!(moveDown:) { 1 } else { -1 });
                return true.into();
            }
            if command == sel!(insertNewline:) || command == sel!(insertNewlineIgnoringFieldEditor:) {
                return self.copy_from_search().into();
            }
            if command == sel!(insertTab:) {
                self.tab_from_search();
                return true.into();
            }
            false
        }
    }
    impl Controller {
        #[unsafe(method(searchChanged:))]
        fn search_changed(&self, _: &NSSearchField) {
            self.refresh_search();
        }
        #[unsafe(method(copyRow:))]
        fn copy_row(&self, sender: &NSButton) {
            let modifiers = NSApplication::sharedApplication(self.mtm())
                .currentEvent()
                .map_or(NSEventModifierFlags::empty(), |event| event.modifierFlags());
            let kind = if modifiers.intersects(NSEventModifierFlags::Command | NSEventModifierFlags::Shift) {
                CopyKind::Next
            } else {
                CopyKind::Current
            };
            self.button_action(sender, RowAction::Copy(kind, AfterCopy::KeepOpen));
        }
        #[unsafe(method(nextRow:))]
        fn next_row(&self, sender: &NSButton) { self.button_action(sender, RowAction::GenerateHotp); }
        #[unsafe(method(menuAction:))]
        fn menu_action(&self, sender: &NSButton) {
            let action = match sender.tag() { 1 => MenuAction::Lock, 2 => MenuAction::NewAccount, 3 => MenuAction::Scan, 4 => MenuAction::Import, 5 => MenuAction::Export, 6 => MenuAction::Settings, 7 => MenuAction::Quit, _ => return };
            (self.ivars().callback)(Action::Menu(action));
        }
        #[unsafe(method(lockVault:))]
        fn lock_vault(&self, _: &NSButton) { (self.ivars().callback)(Action::Menu(MenuAction::Lock)); }
        #[unsafe(method(showMore:))]
        fn show_more(&self, _: &NSButton) { self.toggle_more(); }
        #[unsafe(method(cancelOperation:))]
        fn cancel(&self, _: Option<&objc2::runtime::AnyObject>) { (self.ivars().callback)(Action::Dismiss); }
    }
);
fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}
fn string(text: &str) -> Retained<NSString> {
    NSString::from_str(text)
}
fn label(mtm: MainThreadMarker, text: &str, frame: NSRect, size: f64) -> Retained<NSTextField> {
    let view = NSTextField::labelWithString(&string(text), mtm);
    view.setFrame(frame);
    view.setFont(Some(&NSFont::systemFontOfSize(size)));
    view
}
fn fold(text: &NSString) -> String {
    text.stringByFoldingWithOptions_locale(
        objc2_foundation::NSStringCompareOptions::CaseInsensitiveSearch
            | objc2_foundation::NSStringCompareOptions::DiacriticInsensitiveSearch,
        None,
    )
    .to_string()
}
fn row_title(row: &Row) -> String {
    if row.account.issuer.is_empty() {
        row.account.account.clone()
    } else {
        format!("{}\n{}", row.account.issuer, row.account.account)
    }
}
impl Controller {
    fn new(mtm: MainThreadMarker, callback: Callback) -> Retained<Self> {
        let allocated = Self::alloc(mtm).set_ivars(Ivars {
            callback,
            surface: OnceCell::new(),
            content: OnceCell::new(),
            title: OnceCell::new(),
            lock: OnceCell::new(),
            search: OnceCell::new(),
            more: OnceCell::new(),
            actions: OnceCell::new(),
            action_group: OnceCell::new(),
            settings: OnceCell::new(),
            section_separator: OnceCell::new(),
            expanded: Cell::new(false),
            animate_layout: Cell::new(false),
            scroll: OnceCell::new(),
            document: OnceCell::new(),
            message: OnceCell::new(),
            notice: RefCell::new(None),
            copied: RefCell::new(None),
            rows: RefCell::new(vec![]),
            controls: RefCell::new(vec![]),
            selected: Cell::new(None),
            hidden_at: Cell::new(None),
            epoch: RefCell::new(String::new()),
            focused: RefCell::new(Focus::Search),
            search_selection: Cell::new(NSRange::new(0, 0)),
            rendered_query: RefCell::new(String::new()),
        });
        // SAFETY: Standard Cocoa initializers; delegate targets outlive views.
        let this: Retained<Self> = unsafe {
            msg_send![super(allocated), initWithNibName: std::ptr::null::<NSString>(), bundle: std::ptr::null::<objc2_foundation::NSBundle>()]
        };
        let root: Retained<ContainerView> =
            unsafe { msg_send![ContainerView::alloc(mtm), initWithFrame: rect(0.,0.,380.,480.)] };
        let title = label(mtm, "TopOTP", rect(16., 444., 76., 24.), 16.);
        let lock = lock_button(mtm, &this);
        if let Some(image) = NSImage::imageWithSystemSymbolName_accessibilityDescription(
            &string("lock"),
            Some(&string("Bloquear")),
        ) {
            lock.setImage(Some(&image));
        }
        lock.setBordered(false);
        lock.setControlSize(NSControlSize::Small);
        lock.setFont(Some(&NSFont::systemFontOfSize(12.)));
        lock.setImagePosition(NSCellImagePosition::ImageLeft);
        lock.setImageHugsTitle(true);
        lock.setAlignment(NSTextAlignment::Center);
        lock.setAccessibilityLabel(Some(&string("Bloquear")));
        lock.setToolTip(Some(&string("Bloquear cofre")));
        let search =
            NSSearchField::initWithFrame(NSSearchField::alloc(mtm), rect(14., 406., 352., 28.));
        search.setTag(42);
        search.setPlaceholderString(Some(&string("Buscar contas")));
        search.setAccessibilityLabel(Some(&string("Buscar contas")));
        search.setMaximumRecents(0);
        search.setRecentsAutosaveName(None);
        search.setSendsWholeSearchString(false);
        search.setSendsSearchStringImmediately(true);
        unsafe {
            search.setDelegate(Some(ProtocolObject::from_ref(&*this)));
            search.setTarget(Some(&this));
            search.setAction(Some(sel!(searchChanged:)));
        }
        let scroll =
            NSScrollView::initWithFrame(NSScrollView::alloc(mtm), rect(6., 64., 368., 332.));
        scroll.setHasVerticalScroller(true);
        // Visibility follows the document extent explicitly, including first show.
        scroll.setAutohidesScrollers(false);
        scroll.setDrawsBackground(false);
        let document: Retained<FlippedView> =
            unsafe { msg_send![FlippedView::alloc(mtm), initWithFrame: rect(0.,0.,350.,332.)] };
        scroll.setDocumentView(Some(&document));
        let message = label(mtm, "", rect(16., 40., 348., 18.), 11.);
        message.setTextColor(Some(&NSColor::secondaryLabelColor()));
        let more = unsafe {
            NSButton::buttonWithTitle_target_action(
                &string("Mais"),
                Some(&this),
                Some(sel!(showMore:)),
                mtm,
            )
        };
        more.setAlignment(NSTextAlignment::Left);
        more.setFont(Some(&NSFont::boldSystemFontOfSize(11.)));
        more.setContentTintColor(Some(&NSColor::tertiaryLabelColor()));
        more.setImagePosition(NSCellImagePosition::ImageRight);
        more.setImage(
            NSImage::imageWithSystemSymbolName_accessibilityDescription(
                &string("chevron.right"),
                None,
            )
            .as_deref(),
        );
        more.setAccessibilityLabel(Some(&string("Mais")));
        let action_group = NSView::initWithFrame(NSView::alloc(mtm), rect(12., 42., 356., 0.));
        let mut actions = Vec::new();
        for (index, (tag, title)) in [
            (2, "Nova entrada"),
            (3, "Escanear QR da tela"),
            (4, "Importar"),
            (5, "Exportar"),
            (7, "Sair"),
        ]
        .into_iter()
        .enumerate()
        {
            let item = unsafe {
                NSButton::buttonWithTitle_target_action(
                    &string(title),
                    Some(&this),
                    Some(sel!(menuAction:)),
                    mtm,
                )
            };
            item.setTag(tag);
            item.setFrame(rect(
                0.,
                (layout::ACTION_COUNT - index - 1) as f64 * layout::ACTION_HEIGHT,
                356.,
                layout::ACTION_HEIGHT,
            ));
            item.setAlignment(NSTextAlignment::Left);
            item.setBordered(false);
            item.setAccessibilityLabel(Some(&string(title)));
            action_group.addSubview(&item);
            actions.push(item);
        }
        let settings = unsafe {
            NSButton::buttonWithTitle_target_action(
                &string("Configurações"),
                Some(&this),
                Some(sel!(menuAction:)),
                mtm,
            )
        };
        settings.setTag(6);
        settings.setFrame(rect(12., 6., 356., 26.));
        settings.setAlignment(NSTextAlignment::Left);
        settings.setBordered(false);
        settings.setAccessibilityLabel(Some(&string("Configurações")));
        let section_separator = NSBox::new(mtm);
        section_separator.setBoxType(NSBoxType::Separator);
        let settings_separator = NSBox::new(mtm);
        settings_separator.setBoxType(NSBoxType::Separator);
        settings_separator.setFrame(rect(16., 38., 348., 1.));
        more.setBordered(false);
        root.addSubview(&title);
        root.addSubview(&lock);
        root.addSubview(&search);
        root.addSubview(&scroll);
        root.addSubview(&message);
        root.addSubview(&more);
        root.addSubview(&action_group);
        root.addSubview(&section_separator);
        root.addSubview(&settings_separator);
        root.addSubview(&settings);
        let background = appearance::background(mtm, &root);
        this.setView(&background);
        this.ivars()
            .content
            .set(Retained::into_super(root))
            .unwrap();
        this.ivars().title.set(title).unwrap();
        this.ivars().lock.set(lock).unwrap();
        this.ivars().search.set(search).unwrap();
        this.ivars().more.set(more).unwrap();
        this.ivars().actions.set(actions).unwrap();
        this.ivars().action_group.set(action_group).unwrap();
        this.ivars().settings.set(settings).unwrap();
        this.ivars()
            .section_separator
            .set(section_separator)
            .unwrap();
        this.ivars().scroll.set(scroll).unwrap();
        this.ivars()
            .document
            .set(Retained::into_super(document))
            .unwrap();
        this.ivars().message.set(message).unwrap();
        this.render(true);
        this
    }
    fn layout(&self, count: usize, message: bool) {
        let expanded = self.ivars().expanded.get();
        let surface = self.ivars().surface.get().and_then(Weak::load);
        let available = surface
            .as_ref()
            .map_or(f64::INFINITY, |host| host.available_height());
        let layout = layout::panel(count, expanded, message, available);
        let size = layout.size;
        // NSWindow consults the controller's preferred size while constraining
        // its frame; publish it first to avoid restoring the previous height.
        self.setPreferredContentSize(size);
        // Keep the upper edge anchored while filtering or expanding the menu.
        if let Some(surface) = surface {
            surface.resize(size, self.ivars().animate_layout.replace(false));
        }
        self.view().setFrameSize(size);
        self.ivars()
            .title
            .get()
            .unwrap()
            .setFrame(rect(16., size.height - 34., 76., 22.));
        let lock = self.ivars().lock.get().unwrap();
        lock.setFrame(rect(size.width - 116., size.height - 34., 100., 24.));
        self.ivars()
            .search
            .get()
            .unwrap()
            .setFrame(rect(14., size.height - 66., 352., 26.));
        let scroll = self.ivars().scroll.get().unwrap();
        scroll.setFrame(rect(6., layout.list_y, 368., layout.list_height));
        scroll.setHidden(count == 0);
        self.ivars()
            .message
            .get()
            .unwrap()
            .setFrame(rect(16., layout.message_y, 348., 16.));
        self.ivars()
            .more
            .get()
            .unwrap()
            .setFrame(rect(12., layout.more_y, 356., 22.));
        self.ivars().section_separator.get().unwrap().setFrame(rect(
            16.,
            layout.more_y + 26.,
            348.,
            1.,
        ));
        let group = self.ivars().action_group.get().unwrap();
        group.setFrame(rect(12., 42., 356., layout.actions_height));
        group.setHidden(!expanded);
        self.ivars()
            .more
            .get()
            .unwrap()
            .setAccessibilityExpanded(expanded);
        self.update_more_arrow();
        self.update_key_loop();
    }
    fn toggle_more(&self) {
        if self.ivars().expanded.get()
            && let Some(window) = self.view().window()
            && window.firstResponder().is_some_and(|responder| {
                self.ivars()
                    .actions
                    .get()
                    .unwrap()
                    .iter()
                    .any(|action| responder.isEqual(Some(action)))
            })
        {
            window.makeFirstResponder(Some(&**self.ivars().more.get().unwrap()));
        }
        self.ivars().expanded.set(!self.ivars().expanded.get());
        self.ivars().animate_layout.set(true);
        (self.ivars().callback)(Action::Interact);
        self.render(false);
    }
    fn update_more_arrow(&self) {
        self.ivars().more.get().unwrap().setImage(
            NSImage::imageWithSystemSymbolName_accessibilityDescription(
                &string(if self.ivars().expanded.get() {
                    "chevron.down"
                } else {
                    "chevron.right"
                }),
                None,
            )
            .as_deref(),
        );
    }
    fn update_key_loop(&self) {
        let more = self.ivars().more.get().unwrap();
        let lock = self.ivars().lock.get().unwrap();
        let search = self.ivars().search.get().unwrap();
        let settings = self.ivars().settings.get().unwrap();
        // SAFETY: All key views belong to this retained hierarchy. Hidden actions
        // are excluded explicitly, including when the empty search is disabled.
        unsafe {
            lock.setNextKeyView(Some(if search.isEnabled() {
                &**search
            } else {
                &**more
            }));
            settings.setNextKeyView(Some(lock));
            let mut previous = more;
            if self.ivars().expanded.get() {
                for action in self.ivars().actions.get().unwrap() {
                    previous.setNextKeyView(Some(action));
                    previous = action;
                }
            }
            previous.setNextKeyView(Some(settings));
        }
    }
    fn tab_from_search(&self) {
        let search = self.ivars().search.get().unwrap();
        let Some(window) = search.window() else {
            return;
        };
        let generate = self
            .ivars()
            .selected
            .get()
            .and_then(|index| self.ivars().controls.borrow()[index].next.clone());
        if let Some(generate) = generate {
            window.makeFirstResponder(Some(&generate));
            if window
                .firstResponder()
                .is_some_and(|responder| responder.isEqual(Some(&generate)))
            {
                return;
            }
        }
        window.makeFirstResponder(Some(&**self.ivars().more.get().unwrap()));
    }
    fn tab_from_generate(&self, window: &NSWindow, backwards: bool) -> bool {
        let on_generate = window.firstResponder().is_some_and(|responder| {
            self.ivars()
                .controls
                .borrow()
                .iter()
                .filter_map(|row| row.next.as_ref())
                .any(|generate| responder.isEqual(Some(generate)))
        });
        if !on_generate {
            return false;
        }
        let next: &NSView = if backwards {
            self.ivars().search.get().unwrap()
        } else {
            self.ivars().more.get().unwrap()
        };
        window.makeFirstResponder(Some(next));
        true
    }
    fn button_action(&self, sender: &NSButton, action: RowAction) {
        let Some(id) = sender.identifier().map(|id| id.to_string()) else {
            return;
        };
        let index = self
            .ivars()
            .controls
            .borrow()
            .iter()
            .position(|row| row.id == id);
        if let Some(index) = index {
            self.activate(index, action);
        }
    }
    fn refresh_search(&self) {
        // Repeated notifications on the same query must not reset the selection.
        let search = self.ivars().search.get().unwrap();
        if search.stringValue().to_string() != *self.ivars().rendered_query.borrow() {
            (self.ivars().callback)(Action::Interact);
            self.render(false);
        }
    }
    fn copy_from_search(&self) -> bool {
        let Some(event) = NSApplication::sharedApplication(self.mtm())
            .currentEvent()
            .filter(|event| event.r#type() == NSEventType::KeyDown)
        else {
            return false;
        };
        let modifiers = event.modifierFlags();
        if modifiers.intersects(
            NSEventModifierFlags::Command
                | NSEventModifierFlags::Control
                | NSEventModifierFlags::Option,
        ) {
            return false;
        }
        let kind = if modifiers.contains(NSEventModifierFlags::Shift) {
            CopyKind::Next
        } else {
            CopyKind::Current
        };
        if !event.isARepeat()
            && let Some(index) = self.ivars().selected.get()
        {
            self.activate(index, RowAction::Copy(kind, AfterCopy::Dismiss));
        }
        true
    }
    fn activate(&self, index: usize, action: RowAction) {
        let action = self
            .ivars()
            .controls
            .borrow()
            .get(index)
            .map(|row| match action {
                RowAction::Copy(kind, after_copy) => {
                    // The next button is exclusive to HOTP; modifiers never advance it.
                    let kind = if row.next.is_some() {
                        CopyKind::Current
                    } else {
                        kind
                    };
                    Action::Copy(row.id.clone(), kind, after_copy)
                }
                RowAction::GenerateHotp => Action::Next(row.id.clone()),
            });
        if let Some(action) = action {
            self.select(index);
            (self.ivars().callback)(Action::Interact);
            (self.ivars().callback)(action);
        }
    }
    fn move_selection(&self, direction: isize) {
        let Some(current) = self.ivars().selected.get() else {
            return;
        };
        let count = self.ivars().controls.borrow().len();
        let index = current.saturating_add_signed(direction).min(count - 1);
        self.select(index);
        if index != current {
            (self.ivars().callback)(Action::Interact);
            self.announce_selection();
        }
    }
    fn select(&self, index: usize) {
        if self.ivars().selected.replace(Some(index)) != Some(index) {
            for (i, row) in self.ivars().controls.borrow().iter().enumerate() {
                row.background.set_selected(i == index);
            }
        }
        self.scroll_to_row(index);
    }
    fn scroll_to_row(&self, index: usize) {
        let scroll = self.ivars().scroll.get().unwrap();
        let clip = scroll.contentView();
        let viewport = clip.bounds();
        let row_top = index as f64 * layout::ROW_HEIGHT;
        let min_offset = (row_top + layout::ROW_HEIGHT - viewport.size.height).min(row_top);
        let offset = viewport.origin.y.clamp(min_offset, row_top);
        if offset != viewport.origin.y {
            // Move immediately so repeated arrows cannot leave the highlight offscreen.
            clip.scrollToPoint(NSPoint::new(viewport.origin.x, offset));
            scroll.reflectScrolledClipView(&clip);
        }
    }
    fn save_focus(&self) {
        let search = self.ivars().search.get().unwrap();
        if let Some(editor) = search.currentEditor() {
            self.ivars().search_selection.set(editor.selectedRange());
            *self.ivars().focused.borrow_mut() = Focus::Search;
            return;
        }
        if let Some(responder) = search.window().and_then(|window| window.firstResponder()) {
            if self.ivars().controls.borrow().iter().any(|row| {
                [&row.name, &row.code]
                    .into_iter()
                    .chain(row.next.as_ref())
                    .any(|button| responder.isEqual(Some(button)))
            }) {
                // Reopening starts at the first result, so do not refocus an old row.
                *self.ivars().focused.borrow_mut() = Focus::Search;
            } else if responder.isEqual(Some(self.ivars().more.get().unwrap())) {
                *self.ivars().focused.borrow_mut() = Focus::More;
            } else if responder.isEqual(Some(self.ivars().lock.get().unwrap())) {
                *self.ivars().focused.borrow_mut() = Focus::Lock;
            } else if responder.isEqual(Some(self.ivars().settings.get().unwrap())) {
                *self.ivars().focused.borrow_mut() = Focus::Settings;
            } else if let Some(action) = self
                .ivars()
                .actions
                .get()
                .unwrap()
                .iter()
                .find(|action| responder.isEqual(Some(&***action)))
            {
                *self.ivars().focused.borrow_mut() = Focus::Action(action.tag());
            }
        }
    }
    fn restore_focus(&self, window: &NSWindow) {
        let search = self.ivars().search.get().unwrap();
        match self.ivars().focused.borrow().clone() {
            Focus::Search => {
                if !search.isEnabled() {
                    window.makeFirstResponder(Some(&**self.ivars().more.get().unwrap()));
                } else {
                    window.makeFirstResponder(Some(search));
                }
                if search.isEnabled()
                    && let Some(editor) = search.currentEditor()
                {
                    let range = self.ivars().search_selection.get();
                    let length = search.stringValue().length();
                    let location = range.location.min(length);
                    editor.setSelectedRange(NSRange::new(
                        location,
                        range.length.min(length - location),
                    ));
                }
            }
            Focus::More => {
                window.makeFirstResponder(Some(&**self.ivars().more.get().unwrap()));
            }
            Focus::Lock => {
                window.makeFirstResponder(Some(&**self.ivars().lock.get().unwrap()));
            }
            Focus::Settings => {
                window.makeFirstResponder(Some(&**self.ivars().settings.get().unwrap()));
            }
            Focus::Action(tag) => {
                let action = self
                    .ivars()
                    .actions
                    .get()
                    .unwrap()
                    .iter()
                    .find(|action| action.tag() == tag && self.ivars().expanded.get());
                window.makeFirstResponder(Some(action.unwrap_or(self.ivars().more.get().unwrap())));
            }
        }
    }
    fn clear_codes(&self) {
        self.ivars().notice.borrow_mut().take();
        self.ivars().copied.borrow_mut().take();
        for row in self.ivars().rows.borrow_mut().iter_mut() {
            row.code = None;
            row.next_code = None;
            row.remaining = None;
        }
        for row in self.ivars().controls.borrow().iter() {
            row.background.set_hovered(false);
            row.code.setTitle(&string("— — —"));
            row.set_copied(None);
            row.code.setToolTip(None);
            row.remaining.setStringValue(&string(""));
        }
    }
    fn collapse_hidden(&self) {
        if self.ivars().expanded.replace(false) {
            if matches!(*self.ivars().focused.borrow(), Focus::Action(_)) {
                *self.ivars().focused.borrow_mut() = Focus::More;
            }
            self.ivars().animate_layout.set(false);
            self.render(false);
        }
    }
    fn reset(&self) {
        self.ivars().notice.borrow_mut().take();
        self.ivars().copied.borrow_mut().take();
        self.ivars().rows.borrow_mut().clear();
        self.ivars()
            .search
            .get()
            .unwrap()
            .setStringValue(&string(""));
        self.ivars().selected.set(None);
        self.ivars().hidden_at.set(None);
        self.ivars().epoch.borrow_mut().clear();
        self.ivars().expanded.set(false);
        *self.ivars().focused.borrow_mut() = Focus::Search;
        self.render(true);
        self.ivars().search_selection.set(NSRange::new(0, 0));
        self.ivars()
            .document
            .get()
            .unwrap()
            .scrollPoint(NSPoint::new(0., 0.));
    }
    fn render(&self, reset_selection: bool) {
        let search = self.ivars().search.get().unwrap();
        let text = search.stringValue();
        let query_text = text.to_string();
        let query_changed = *self.ivars().rendered_query.borrow() != query_text;
        *self.ivars().rendered_query.borrow_mut() = query_text;
        let query = fold(&text);
        let rows = self.ivars().rows.borrow();
        let filtered: Vec<_> = rows
            .iter()
            .filter(|row| {
                fold(&string(&format!(
                    "{} {}",
                    row.account.issuer, row.account.account
                )))
                .contains(&query)
            })
            .collect();
        search.setEnabled(!rows.is_empty());
        let notice = {
            let mut notice = self.ivars().notice.borrow_mut();
            if notice
                .as_ref()
                .is_some_and(|(_, at)| at.elapsed() >= Duration::from_secs(3))
            {
                notice.take();
            }
            notice.as_ref().map(|(text, _)| text.clone())
        };
        let message = notice.unwrap_or_else(|| {
            if rows.is_empty() {
                "Nenhuma conta cadastrada.".into()
            } else if filtered.is_empty() {
                "Nenhuma conta encontrada.".into()
            } else {
                String::new()
            }
        });
        self.layout(filtered.len(), !message.is_empty());
        self.ivars()
            .message
            .get()
            .unwrap()
            .setHidden(message.is_empty());
        let controls = self.ivars().controls.borrow();
        let same = controls
            .iter()
            .map(|row| (&row.id, row.next.is_some()))
            .eq(filtered
                .iter()
                .map(|row| (&row.account.id, row.account.kind == OtpKind::Hotp)));
        let previous = self.ivars().selected.get();
        let previous_row = previous.and_then(|index| controls.get(index));
        // Track the same account across live updates even if its position changes.
        let retained = if reset_selection || query_changed {
            None
        } else {
            previous_row
                .and_then(|control| filtered.iter().position(|row| row.account.id == control.id))
        };
        let selected = retained.or_else(|| filtered.first().map(|_| 0));
        let selected_account_changed =
            previous_row.map(|row| &row.id) != selected.map(|index| &filtered[index].account.id);
        self.ivars().selected.set(selected);
        drop(controls);
        let mtm = self.mtm();
        if !same {
            self.ivars().controls.borrow_mut().clear();
            let document = self.ivars().document.get().unwrap();
            for child in document.subviews() {
                child.removeFromSuperview();
            }
            document.setFrame(rect(
                0.,
                0.,
                350.,
                filtered.len() as f64 * layout::ROW_HEIGHT,
            ));
            for (index, row) in filtered.iter().enumerate() {
                let background = RowView::new(
                    mtm,
                    rect(
                        0.,
                        index as f64 * layout::ROW_HEIGHT,
                        350.,
                        layout::ROW_HEIGHT,
                    ),
                );
                let name = unsafe {
                    NSButton::buttonWithTitle_target_action(
                        &string(&row_title(row)),
                        Some(self),
                        Some(sel!(copyRow:)),
                        mtm,
                    )
                };
                name.setFrame(rect(8., 3., 180., 38.));
                name.setAlignment(NSTextAlignment::Left);
                name.setBezelStyle(NSBezelStyle::AccessoryBar);
                name.setBordered(false);
                name.setFont(Some(&NSFont::systemFontOfSize(12.)));
                name.setIdentifier(Some(&string(&row.account.id)));
                if let Some(cell) = name.cell() {
                    cell.setWraps(true);
                    cell.setUsesSingleLineMode(false);
                }
                let code = unsafe {
                    NSButton::buttonWithTitle_target_action(
                        &string(""),
                        Some(self),
                        Some(sel!(copyRow:)),
                        mtm,
                    )
                };
                code.setFrame(rect(208., 0., 134., 25.));
                code.setBordered(false);
                code.setIdentifier(Some(&string(&row.account.id)));
                code.setFont(Some(&NSFont::monospacedDigitSystemFontOfSize_weight(
                    17., 0.5,
                )));
                let remaining = label(mtm, "", rect(196., 25., 146., 14.), 9.);
                remaining.setAlignment(NSTextAlignment::Right);
                remaining.setFont(Some(&NSFont::monospacedDigitSystemFontOfSize_weight(
                    9., 0.,
                )));
                remaining.setTextColor(Some(&NSColor::secondaryLabelColor()));
                remaining.setHidden(row.account.kind == OtpKind::Hotp);
                let next = if row.account.kind == OtpKind::Hotp {
                    let next = unsafe {
                        NSButton::buttonWithTitle_target_action(
                            &string("Gerar próximo"),
                            Some(self),
                            Some(sel!(nextRow:)),
                            mtm,
                        )
                    };
                    next.setFrame(rect(216., 25., 126., 16.));
                    next.setBordered(false);
                    next.setFont(Some(&NSFont::systemFontOfSize(10.)));
                    next.setIdentifier(Some(&string(&row.account.id)));
                    next.setAccessibilityLabel(Some(&string(&format!(
                        "Gerar próximo código de {} {}",
                        row.account.issuer, row.account.account
                    ))));
                    Some(next)
                } else {
                    None
                };
                background.addSubview(&name);
                background.addSubview(&code);
                background.addSubview(&remaining);
                if let Some(next) = &next {
                    background.addSubview(next);
                }
                document.addSubview(&background);
                self.ivars().controls.borrow_mut().push(RowControls {
                    id: row.account.id.clone(),
                    background,
                    name,
                    code,
                    remaining,
                    next,
                });
            }
        }
        let document = self.ivars().document.get().unwrap();
        let scroll = self.ivars().scroll.get().unwrap();
        // Auto-hiding depends on the updated document extent, not its old size.
        scroll.setHasVerticalScroller(
            filtered.len() as f64 * layout::ROW_HEIGHT > scroll.frame().size.height,
        );
        let clip = scroll.contentView();
        scroll.reflectScrolledClipView(&clip);
        let max_scroll = (document.frame().size.height - clip.bounds().size.height).max(0.);
        let offset = clip.bounds().origin;
        document.scrollPoint(NSPoint::new(offset.x, offset.y.clamp(0., max_scroll)));
        for (index, (control, row)) in self
            .ivars()
            .controls
            .borrow()
            .iter()
            .zip(filtered.iter())
            .enumerate()
        {
            control.background.set_selected(selected == Some(index));
            control.name.setTitle(&string(&row_title(row)));
            control.name.setAccessibilityLabel(Some(&string(&format!(
                "Copiar código de {} {}",
                row.account.issuer, row.account.account
            ))));
            let code = row
                .code
                .as_deref()
                .map(|code| format!("{} {}", &code[..code.len() / 2], &code[code.len() / 2..]))
                .unwrap_or_else(|| "— — —".into());
            control.code.setTitle(&string(&code));
            control.code.setEnabled(row.code.is_some());
            let copied = self
                .ivars()
                .copied
                .borrow()
                .as_ref()
                .filter(|(id, _, at)| {
                    id == &row.account.id && at.elapsed() < Duration::from_secs(2)
                })
                .map(|(_, kind, _)| *kind);
            control.set_copied(copied);
            let preview = row
                .next_code
                .as_deref()
                .map(|code| {
                    let formatted =
                        format!("{} {}", &code[..code.len() / 2], &code[code.len() / 2..]);
                    match row.remaining {
                        Some(seconds) => format!("{formatted} · {seconds} s"),
                        None => formatted,
                    }
                })
                .unwrap_or_default();
            control.remaining.setStringValue(&string(&preview));
        }
        self.ivars()
            .message
            .get()
            .unwrap()
            .setStringValue(&string(&message));
        if let Some(index) = selected
            && (retained.is_none() || selected != previous)
        {
            self.scroll_to_row(index);
        }
        if !reset_selection && selected_account_changed {
            self.announce_selection();
        }
    }
    fn announce_selection(&self) {
        let search = self.ivars().search.get().unwrap();
        if search.currentEditor().is_some()
            && let Some(index) = self.ivars().selected.get()
        {
            let label =
                NSAccessibility::accessibilityLabel(&*self.ivars().controls.borrow()[index].name);
            if let Some(label) = label {
                self.announce(&label.to_string());
            }
        }
    }
    fn announce(&self, text: &str) {
        let announcement = string(text);
        let priority = NSNumber::new_isize(NSAccessibilityPriorityLevel::Medium.0);
        // SAFETY: A main-thread view and Apple's documented key/value types.
        unsafe {
            let info = NSDictionary::from_slices(
                &[NSAccessibilityAnnouncementKey, NSAccessibilityPriorityKey],
                &[&*announcement as &objc2::runtime::AnyObject, &*priority],
            );
            NSAccessibilityPostNotificationWithUserInfo(
                &self.view(),
                NSAccessibilityAnnouncementRequestedNotification,
                Some(&info),
            );
        }
    }
}
struct Panel {
    controller: Retained<Controller>,
    surface: Retained<Surface>,
}
thread_local! { static PANEL: RefCell<Option<Panel>> = const { RefCell::new(None) }; }
pub fn install(callback: Callback) {
    let mtm = MainThreadMarker::new().expect("AppKit requires the main thread");
    let controller = Controller::new(mtm, callback);
    let surface = Surface::new(mtm, &controller);
    controller
        .ivars()
        .surface
        .set(Weak::from_retained(&surface))
        .ok()
        .unwrap();
    PANEL.with(|slot| {
        *slot.borrow_mut() = Some(Panel {
            controller,
            surface,
        })
    });
}
pub fn show(anchor: &NSStatusBarButton, rows: Vec<Row>, epoch: &str) {
    PANEL.with(|slot| {
        if let Some(panel) = slot.borrow().as_ref() {
            if !panel.surface.set_anchor(anchor) {
                return;
            }
            let ivars = panel.controller.ivars();
            if *ivars.epoch.borrow() != epoch
                || ivars
                    .hidden_at
                    .get()
                    .is_some_and(|at| at.elapsed() >= Duration::from_secs(30))
            {
                panel.controller.reset();
            }
            *ivars.epoch.borrow_mut() = epoch.into();
            ivars.hidden_at.set(None);
            *ivars.rows.borrow_mut() = rows;
            panel.controller.render(true);
            if panel.surface.show_below() {
                panel.controller.restore_focus(&panel.surface);
                panel.controller.announce_selection();
            }
        }
    });
}
pub fn update(rows: Vec<Row>, epoch: &str) {
    PANEL.with(|slot| {
        if let Some(panel) = slot.borrow().as_ref()
            && panel.surface.isVisible()
            && *panel.controller.ivars().epoch.borrow() == epoch
        {
            *panel.controller.ivars().rows.borrow_mut() = rows;
            panel.controller.render(false);
        }
    });
}
pub fn hide() {
    let surface = PANEL.with(|slot| slot.borrow().as_ref().map(|panel| panel.surface.clone()));
    if let Some(surface) = surface {
        surface.hide();
    }
}
pub fn reset() {
    hide();
    PANEL.with(|slot| {
        if let Some(panel) = slot.borrow().as_ref() {
            panel.controller.reset();
        }
    });
}
pub fn expire_hidden() {
    PANEL.with(|slot| {
        if let Some(panel) = slot.borrow().as_ref()
            && !panel.surface.isVisible()
            && panel
                .controller
                .ivars()
                .hidden_at
                .get()
                .is_some_and(|at| at.elapsed() >= Duration::from_secs(30))
        {
            panel.controller.reset();
        }
    });
}
/// Called only after a successful, still-authorized clipboard operation.
pub fn copied(id: &str, kind: CopyKind, after_copy: AfterCopy) {
    let controller = PANEL.with(|slot| {
        slot.borrow()
            .as_ref()
            .filter(|panel| panel.surface.isVisible())
            .map(|panel| panel.controller.clone())
    });
    let Some(controller) = controller else {
        return;
    };
    let announcement = if kind == CopyKind::Next {
        "Próximo código copiado"
    } else {
        "Código copiado"
    };
    if after_copy == AfterCopy::Dismiss {
        controller.announce(announcement);
        (controller.ivars().callback)(Action::Dismiss);
        return;
    }
    if !controller
        .ivars()
        .rows
        .borrow()
        .iter()
        .any(|row| row.account.id == id)
    {
        return;
    }
    let ticket = Instant::now();
    controller.ivars().notice.borrow_mut().take();
    *controller.ivars().copied.borrow_mut() = Some((id.into(), kind, ticket));
    controller.render(false);

    // A nonvisual announcement keeps confirmation available to VoiceOver.
    controller.announce(announcement);
    let weak = Weak::from_retained(&controller);
    let block = RcBlock::new(move |_: std::ptr::NonNull<NSTimer>| {
        if let Some(controller) = weak.load() {
            let current = controller
                .ivars()
                .copied
                .borrow()
                .as_ref()
                .is_some_and(|(_, _, at)| *at == ticket);
            if current {
                controller.ivars().copied.borrow_mut().take();
                controller.render(false);
            }
        }
    });
    // SAFETY: One-shot timer and controller remain on the main run loop. The
    // ticket prevents an older timer from clearing a newer copy confirmation.
    unsafe {
        let timer = NSTimer::timerWithTimeInterval_repeats_block(2., false, &block);
        NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
    }
}
pub fn notice(text: &str) {
    PANEL.with(|slot| {
        if let Some(panel) = slot.borrow().as_ref()
            && panel.surface.isVisible()
        {
            *panel.controller.ivars().notice.borrow_mut() = if text.is_empty() {
                None
            } else {
                Some((text.into(), Instant::now()))
            };
            panel.controller.render(false);
        }
    });
}
pub fn error_message(text: &str) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&string("TopOTP"));
    alert.setInformativeText(&string(text));
    alert.addButtonWithTitle(&string("OK"));
    let _ = alert.runModal();
}
#[cfg(feature = "native-ui-probe")]
mod probe;
#[cfg(feature = "native-ui-probe")]
pub use probe::run as probe;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_folds_unicode_without_changing_labels() {
        assert_eq!(fold(&string("Serviço ÁGUA")), "servico agua");
        assert!(fold(&string("AÇÃO")).contains("acao"));
    }
}
