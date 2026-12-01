//! Tests of the setting defaults and of the poll interval range. Each test
//! must finish within 2 seconds (`puron_testkit::limit`). Stored values
//! are given inline.

use puron_core::settings::{self, Settings, Stored, TemperatureUnit, TextSize};

const LIMIT: u64 = 2;

/// The default of each setting, written out here rather than taken from
/// the code under test, so that a changed default fails a test.
fn defaults() -> Settings {
    Settings {
        poll_interval_secs: 5,
        show_panel_icons: true,
        show_panel_labels: true,
        panel_text_size: TextSize::MatchPanel,
        dock_text_size: TextSize::MatchPanel,
        temperature_unit: TemperatureUnit::Celsius,
        show_temperature_unit: true,
        show_rotation_rate_unit: true,
        show_voltage_unit: true,
        show_power_unit: true,
        show_decimals: false,
        provider_lm_sensors: true,
        provider_liquidctl: false,
        provider_nvidia: false,
        provider_udisks2: false,
        provider_nvme: false,
        provider_lm_sensors_drives: true,
        show_temperature: true,
        show_rotation_rate: true,
        show_voltage: true,
        show_power: true,
        debug_logging: false,
        pinned: None,
        old_cpu_source: None,
    }
}

#[test]
fn c_core_settings_1() {
    puron_testkit::limit("C-core.settings-1", LIMIT, || {
        let s = settings::settings(&Stored::default());
        // Nothing stored, as on a new install: there is no pinned list.
        assert_eq!(s.pinned, None);
        // A stored empty list stays empty, unlike a list never stored.
        let empty = settings::settings(&Stored {
            pinned: Some(Vec::new()),
            ..Stored::default()
        });
        assert_eq!(empty.pinned, Some(Vec::new()));
    });
}

#[test]
fn c_core_settings_2() {
    puron_testkit::limit("C-core.settings-2", LIMIT, || {
        assert_eq!(settings::settings(&Stored::default()), defaults());
        assert_eq!(Settings::default(), defaults());
    });
}

#[test]
fn c_core_settings_3() {
    puron_testkit::limit("C-core.settings-3", LIMIT, || {
        for (stored, want) in [(0, 1), (1, 1), (60, 60), (61, 60), (4294967295, 60)] {
            let s = settings::settings(&Stored {
                poll_interval_secs: Some(stored),
                ..Stored::default()
            });
            assert_eq!(s.poll_interval_secs, want, "stored {stored}");
        }
    });
}

#[test]
fn c_core_settings_4() {
    puron_testkit::limit("C-core.settings-4", LIMIT, || {
        let s = settings::settings(&Stored {
            poll_interval_secs: None,
            ..Stored::default()
        });
        assert_eq!(s.poll_interval_secs, 5);
    });
}

#[test]
fn c_core_settings_5() {
    puron_testkit::limit("C-core.settings-5", LIMIT, || {
        let stored = Stored {
            poll_interval_secs: Some(7),
            show_panel_icons: Some(false),
            show_panel_labels: Some(false),
            panel_text_size: Some(TextSize::Px20),
            dock_text_size: Some(TextSize::Px12),
            temperature_unit: Some(TemperatureUnit::Fahrenheit),
            show_temperature_unit: Some(false),
            show_rotation_rate_unit: Some(false),
            show_voltage_unit: Some(false),
            show_power_unit: Some(false),
            show_decimals: Some(true),
            provider_lm_sensors: Some(false),
            provider_liquidctl: Some(true),
            provider_nvidia: Some(true),
            provider_udisks2: Some(true),
            provider_nvme: Some(true),
            provider_lm_sensors_drives: Some(false),
            show_temperature: Some(false),
            show_rotation_rate: Some(false),
            show_voltage: Some(false),
            show_power: Some(false),
            debug_logging: Some(true),
            pinned: Some(vec!["a".to_string(), "a".to_string()]),
            old_cpu_source: Some("k".to_string()),
        };
        let want = Settings {
            poll_interval_secs: 7,
            show_panel_icons: false,
            show_panel_labels: false,
            panel_text_size: TextSize::Px20,
            dock_text_size: TextSize::Px12,
            temperature_unit: TemperatureUnit::Fahrenheit,
            show_temperature_unit: false,
            show_rotation_rate_unit: false,
            show_voltage_unit: false,
            show_power_unit: false,
            show_decimals: true,
            provider_lm_sensors: false,
            provider_liquidctl: true,
            provider_nvidia: true,
            provider_udisks2: true,
            provider_nvme: true,
            provider_lm_sensors_drives: false,
            show_temperature: false,
            show_rotation_rate: false,
            show_voltage: false,
            show_power: false,
            debug_logging: true,
            pinned: Some(vec!["a".to_string(), "a".to_string()]),
            old_cpu_source: Some("k".to_string()),
        };
        // Every stored value differs from its default, so a stored value
        // that is ignored for any one setting makes the comparison fail.
        assert_ne!(want.poll_interval_secs, defaults().poll_interval_secs);
        assert_eq!(settings::settings(&stored), want);

        let one_unusable = Stored {
            show_power: None,
            ..stored
        };
        assert_eq!(
            settings::settings(&one_unusable),
            Settings {
                show_power: true,
                ..want
            }
        );
    });
}

#[test]
fn c_core_settings_6() {
    puron_testkit::limit("c_core_settings_6", LIMIT, || {
        // Each text size against the pixel size it must give, written out
        // here. MatchPanel has no fixed size, because its size comes from
        // the panel or dock. Every fixed size, the smallest (10) and the
        // largest (24) included, must give its own number of pixels, so a
        // `fixed_px` that returns no size, or one size for all of them,
        // fails.
        let want = [
            (TextSize::MatchPanel, None),
            (TextSize::Px10, Some(10)),
            (TextSize::Px12, Some(12)),
            (TextSize::Px14, Some(14)),
            (TextSize::Px16, Some(16)),
            (TextSize::Px18, Some(18)),
            (TextSize::Px20, Some(20)),
            (TextSize::Px24, Some(24)),
        ];
        // The table holds every value of the type, in the order of the
        // settings window, so a value added later without a row fails.
        let sizes: Vec<TextSize> = want.iter().map(|(size, _)| *size).collect();
        assert_eq!(sizes, TextSize::ALL.to_vec());
        for (size, px) in want {
            assert_eq!(size.fixed_px(), px, "{size:?}");
        }
    });
}
