//! Update eligibility after the user changes a preference.

use app_core::settings::Settings;

#[test]
fn opting_out_blocks_queued_checks_and_keeps_manual_checks_available() {
    let mut settings = Settings::default();
    assert!(settings.automatic_updates());
    assert!(settings.allows_check(false));
    for enabled in [false, false, true] {
        settings.set_automatic_updates(enabled);
        assert_eq!(settings.automatic_updates(), enabled);
        assert_eq!(settings.allows_check(false), enabled);
        assert!(settings.allows_check(true));
    }
}
