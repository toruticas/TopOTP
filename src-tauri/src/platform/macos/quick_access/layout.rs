use objc2_foundation::NSSize;

pub(super) const WIDTH: f64 = 380.;
pub(super) const ROW_HEIGHT: f64 = 44.;
pub(super) const ACTION_HEIGHT: f64 = 24.;
pub(super) const ACTION_COUNT: usize = 5;
const CHROME_HEIGHT: f64 = 148.;
const MESSAGE_HEIGHT: f64 = 18.;
const MAX_HEIGHT: f64 = 480.;

pub(super) struct Layout {
    pub size: NSSize,
    pub list_height: f64,
    pub list_y: f64,
    pub message_y: f64,
    pub more_y: f64,
    pub actions_height: f64,
}
pub(super) fn panel(count: usize, expanded: bool, message: bool, available_height: f64) -> Layout {
    let actions_height = if expanded {
        ACTION_COUNT as f64 * ACTION_HEIGHT
    } else {
        0.
    };
    let message_height = if message { MESSAGE_HEIGHT } else { 0. };
    let chrome = CHROME_HEIGHT + actions_height + message_height;
    let list_height = (count as f64 * ROW_HEIGHT)
        .min(MAX_HEIGHT - CHROME_HEIGHT - message_height)
        .min((available_height - chrome).max(0.));
    Layout {
        size: NSSize::new(WIDTH, chrome + list_height),
        list_height,
        list_y: 76. + actions_height + message_height,
        message_y: 74. + actions_height,
        more_y: 42. + actions_height,
        actions_height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accordion_adds_its_height_without_reducing_the_capped_list() {
        for expanded in [false, true] {
            for message in [false, true] {
                let empty = panel(0, expanded, message, 1000.);
                let one = panel(1, expanded, message, 1000.);
                assert_eq!(one.list_height, ROW_HEIGHT);
                assert_eq!(one.size.height, empty.size.height + ROW_HEIGHT);
                assert_eq!(
                    panel(1000, expanded, message, 1000.).size,
                    NSSize::new(380., if expanded { 600. } else { 480. })
                );
            }
        }
        assert_eq!(panel(0, false, true, 1000.).size.height, 166.);
        assert_eq!(panel(1, false, false, 1000.).size.height, 192.);
        assert_eq!(panel(1, true, false, 1000.).size.height, 312.);
        assert_eq!(panel(1, false, true, 1000.).size.height, 210.);
    }
    #[test]
    fn actions_and_settings_stay_outside_the_scrolling_list() {
        for message in [false, true] {
            let collapsed = panel(12, false, message, 1000.);
            let expanded = panel(12, true, message, 1000.);
            assert_eq!(expanded.actions_height, 120.);
            assert_eq!(expanded.more_y - expanded.actions_height, collapsed.more_y);
            assert_eq!(expanded.list_y + expanded.list_height, 528.);
            assert_eq!(collapsed.list_y + collapsed.list_height, 408.);
            assert!(expanded.more_y + 22. < expanded.list_y);
        }
        assert_eq!(panel(12, false, false, 1000.).list_height, 332.);
        assert_eq!(panel(12, true, false, 1000.).list_height, 332.);
    }
    #[test]
    fn expansion_still_fits_the_available_monitor_height() {
        for message in [false, true] {
            let short = panel(12, true, message, 550.);
            assert_eq!(short.size.height, 550.);
            assert!(short.list_height > 0.);
            assert_eq!(short.list_y + short.list_height, short.size.height - 72.);
            assert_eq!(panel(12, false, message, 430.).size.height, 430.);
        }
    }
}
