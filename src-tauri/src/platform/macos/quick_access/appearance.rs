//! Semantic system materials, with no application background color or tint.
use super::*;

pub(super) fn background(mtm: MainThreadMarker, content: &NSView) -> Retained<NSView> {
    content.setAutoresizingMask(
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
    );
    if objc2::available!(macos = 26.0) {
        let glass =
            NSGlassEffectView::initWithFrame(NSGlassEffectView::alloc(mtm), content.frame());
        // Leave style, tint and appearance at AppKit defaults. Embed through
        // contentView: arbitrary glass subviews have no guaranteed z-order.
        glass.setCornerRadius(16.);
        glass.setContentView(Some(content));
        Retained::into_super(glass)
    } else {
        legacy_background(mtm, content)
    }
}
pub(super) fn legacy_background(mtm: MainThreadMarker, content: &NSView) -> Retained<NSView> {
    let effect = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(mtm), content.frame());
    effect.setMaterial(NSVisualEffectMaterial::Popover);
    effect.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
    effect.setWantsLayer(true);
    if let Some(layer) = effect.layer() {
        layer.setCornerRadius(16.);
        layer.setMasksToBounds(true);
    }
    effect.addSubview(content);
    Retained::into_super(effect)
}
