//! Tests of the Settings page through the applet's state machine: what
//! each control's change stores, how the shown values follow changes
//! reported by the settings watch, what leaving the page takes, and where
//! the page stands among the popup's pages.
//!
//! The tests drive `App` with a fake engine handle and without a display.
//! Each one builds its own settings tree from a fixture of
//! `puron_testkit::cfg` in a temporary directory. Where a test needs
//! another process to store a setting, it runs this test binary again as
//! `x_cfg_writer`.
#![allow(non_snake_case)]

mod common;

use std::path::Path;
use std::sync::{mpsc, Arc};
use std::time::Duration;

use common::*;
use puron_applet::app::{App, Command, Event, Output, Page, PinPhase};
use puron_applet::settings::{Choice, DefaultsRow, Edit, Item, Kind, Plan};
use puron_applet::view::View;
use puron_config::{Config, Delivery, StoreResult, Value, RESET_ORDER};
use puron_core::menu::Update;
use puron_core::settings::{Settings, TemperatureUnit, TextSize};
use puron_testkit::cfg::{self, Cfg};
use puron_testkit::eng;

/// The time limit of each test, in seconds.
const LIMIT: u64 = 5;
/// How long to wait for a watch delivery.
const WAIT: Duration = Duration::from_secs(2);

/// The variable that turns this binary into the config writer, and holds
/// what it stores.
const WRITER: &str = "PURON_CFG_WRITER";

/// The config writer: not a test, but a helper that `writer` runs in a
/// second process. When `PURON_CFG_WRITER` holds `<root>\t<key>\t<RON
/// value>`, it stores that value and passes only if the store succeeds.
/// Without the variable it does nothing and passes.
#[test]
fn x_cfg_writer() {
    let Ok(args) = std::env::var(WRITER) else {
        return;
    };
    // The store must finish within 2 s.
    puron_testkit::limit("X-cfg-writer", 2, move || {
        let mut parts = args.splitn(3, '\t');
        let (root, key, ron) = (
            parts.next().unwrap(),
            parts.next().unwrap(),
            parts.next().unwrap(),
        );
        assert_eq!(cfg::writer_main(Path::new(root), key, ron), 0, "stored");
    });
}

/// Stores `ron` under `key` from a second process, as another program
/// would, and fails the test unless that store succeeds.
fn writer(root: &Path, key: &str, ron: &str) {
    let status = puron_testkit::rerun_self("x_cfg_writer")
        .env(WRITER, format!("{}\t{key}\t{ron}", root.display()))
        .stdout(std::process::Stdio::null())
        .status()
        .expect("run X-cfg-writer");
    assert!(status.success(), "X-cfg-writer {key} {ron}: {status}");
}

/// Fails the test when it runs as root, which can write any file and so
/// would defeat a test of a read-only settings directory.
fn not_root() {
    puron_testkit::host_need("a test user who is not root", "test \"$(id -u)\" -ne 0");
}

/// An applet over the fixture's settings, started, with the Settings
/// page shown. The event Settings stores nothing.
fn open_with(fx: &Cfg, h: &Arc<eng::Handle>) -> App {
    common::start_in_english();
    let mut a = app(&fx.root, h);
    a.handle(Event::Start);
    assert_eq!(stores(&a.handle(Event::Settings)), vec![], "Settings");
    a
}

fn open(fx: &Cfg) -> App {
    open_with(fx, &handle(0))
}

/// The Settings plan that the applet draws now.
fn plan(a: &App) -> Plan {
    View::of(a).settings_page.expect("a Settings plan")
}

/// Starts a watch of the fixture's settings, as the event loop does, and
/// returns a receiver of its deliveries.
fn watch(fx: &Cfg) -> (puron_config::Watch, mpsc::Receiver<Delivery>) {
    let (tx, rx) = mpsc::channel();
    let watch = Config::new(&fx.root)
        .watch(move |d| {
            let _ = tx.send(d);
        })
        .expect("the watch starts");
    (watch, rx)
}

/// Waits up to 2 s for a delivery, hands it to the applet, then hands on
/// any further delivery that arrives within 200 ms of the previous one.
/// Returns the applet's outputs.
fn deliver(a: &mut App, rx: &mpsc::Receiver<Delivery>) -> Vec<Output> {
    let mut out = Vec::new();
    let first = rx.recv_timeout(WAIT).expect("a delivery within 2 s");
    out.extend(a.handle(Event::Delivery(first)));
    while let Ok(d) = rx.recv_timeout(Duration::from_millis(200)) {
        out.extend(a.handle(Event::Delivery(d)));
    }
    out
}

/// The key and value of each stored setting in `out`, in order.
fn stores(out: &[Output]) -> Vec<(&'static str, Value)> {
    out.iter()
        .filter_map(|o| match o {
            Output::Setting { key, value, .. } => Some((*key, value.clone())),
            _ => None,
        })
        .collect()
}

/// The result of each stored setting in `out`, in order.
fn results(out: &[Output]) -> Vec<StoreResult> {
    out.iter()
        .filter_map(|o| match o {
            Output::Setting { result, .. } => Some(*result),
            _ => None,
        })
        .collect()
}

/// The item with number `n`, wherever the page shows it.
fn item(plan: &Plan, n: usize) -> Item {
    plan.items()
        .into_iter()
        .find(|i| i.number == n)
        .unwrap_or_else(|| panic!("item {n}"))
        .clone()
}

/// What each item shows, as text: the number field's value, `on` or
/// `off` for a switch, or the text of the selected list entry, in the
/// order of the item numbers. The page shows item 21 third, under item 2,
/// so the place on the page is not the number.
fn shown(plan: &Plan) -> Vec<String> {
    let mut items = plan.items();
    items.sort_by_key(|i| i.number);
    items
        .iter()
        .map(|i| match &i.control {
            Kind::Number { value, .. } => value.to_string(),
            Kind::Switch(on) => if *on { "on" } else { "off" }.to_string(),
            Kind::List { items, shown } => items[*shown].clone(),
        })
        .collect()
}

fn switch_of(plan: &Plan, n: usize) -> bool {
    match item(plan, n).control {
        Kind::Switch(on) => on,
        c => panic!("item {n} is not a switch: {c:?}"),
    }
}

/// The number field's state: its value, its text, and whether − and +
/// are enabled.
fn field(plan: &Plan) -> (u32, String, bool, bool) {
    match item(plan, 1).control {
        Kind::Number {
            value,
            text,
            minus,
            plus,
            ..
        } => (value, text, minus, plus),
        c => panic!("item 1 is not the number field: {c:?}"),
    }
}

fn edit(a: &mut App, e: Edit) -> Vec<Output> {
    a.handle(Event::Edit(e))
}

fn set_switch(a: &mut App, n: usize, on: bool) -> Vec<Output> {
    edit(
        a,
        Edit::Change {
            item: n,
            choice: Choice::Switch(on),
        },
    )
}

/// Turns the switch of item `n` to the other position.
fn toggle(a: &mut App, n: usize) -> Vec<Output> {
    let on = switch_of(&plan(a), n);
    set_switch(a, n, !on)
}

/// What each item shows when nothing is stored, in the order of the item
/// numbers.
const DEFAULTS: [&str; 21] = [
    "5",
    "on",
    "Match panel size",
    "Match dock size",
    "°C",
    "on",
    "on",
    "on",
    "on",
    "off",
    "on",
    "off",
    "off",
    "on",
    "off",
    "off",
    "on",
    "on",
    "on",
    "on",
    "on",
];

/// Showing the page on entries of the wrong type, receiving a change that
/// another process made, going Back, showing the page again and closing
/// the popup stores nothing and changes no other entry. The items whose
/// entries are of the wrong type show their defaults.
#[test]
fn c_applet_app_35() {
    puron_testkit::limit("C-applet.app-35", LIMIT, || {
        let fx = cfg::build("wrong");
        let key = Path::new(cfg::ID_DIR).join("show_voltage");
        let mut before = fx.tree();
        before.remove(&key);
        let mut a = open(&fx);
        let (_watch, rx) = watch(&fx);
        let mut out = Vec::new();
        writer(&fx.root, "show_voltage", "true");
        out.extend(deliver(&mut a, &rx));
        let shown_plan = plan(&a);
        out.extend(a.handle(Event::Back));
        out.extend(a.handle(Event::Settings));
        out.extend(a.handle(Event::PopupClosed));
        assert_eq!(stores(&out), vec![], "Store list");
        let mut after = fx.tree();
        after.remove(&key);
        assert_eq!(after, before, "entries other than show_voltage, none added");
        assert!(switch_of(&shown_plan, 20), "show_power shown on");
        assert_eq!(shown(&shown_plan)[4], "°C", "temperature_unit shown");
    });
}

/// The keys of the 16 switches (items 2 and 6 to 20), in item order.
const SWITCH_KEYS: [&str; 16] = [
    "show_panel_icons",
    "show_temperature_unit",
    "show_rotation_rate_unit",
    "show_voltage_unit",
    "show_power_unit",
    "show_decimals",
    "provider_lm_sensors",
    "provider_liquidctl",
    "provider_nvidia",
    "provider_lm_sensors_drives",
    "provider_udisks2",
    "provider_nvme",
    "show_temperature",
    "show_rotation_rate",
    "show_voltage",
    "show_power",
];

/// Turning every switch once from its default stores each new value at
/// once, under the switch's own key, in order, and each store succeeds.
/// A new load of the settings gives every switch turned.
#[test]
fn c_applet_app_36() {
    puron_testkit::limit("C-applet.app-36", LIMIT, || {
        let fx = cfg::build("empty-none");
        let mut a = open(&fx);
        let switches: Vec<usize> = std::iter::once(2).chain(6..=20).collect();
        let mut out = Vec::new();
        for &n in &switches {
            let o = toggle(&mut a, n);
            assert_eq!(stores(&o).len(), 1, "item {n} stores at its change");
            out.extend(o);
        }
        let want: Vec<(&str, Value)> = switches
            .iter()
            .zip(SWITCH_KEYS)
            .map(|(&n, k)| (k, Value::Bool(DEFAULTS[n - 1] == "off")))
            .collect();
        assert_eq!(stores(&out), want, "Store list");
        assert!(
            results(&out).iter().all(|r| *r == StoreResult::Stored),
            "each stored"
        );
        let mut again = open(&fx);
        let got = shown(&plan(&again));
        for &n in &switches {
            let want = if DEFAULTS[n - 1] == "on" { "off" } else { "on" };
            assert_eq!(got[n - 1], want, "item {n} after a new Load");
        }
        assert_eq!(stores(&again.handle(Event::Back)), vec![]);
    });
}

/// The unit list offers °C and °F. Choosing °F stores it; choosing °F
/// again stores nothing; choosing °C stores it.
#[test]
fn c_applet_app_37() {
    puron_testkit::limit("C-applet.app-37", LIMIT, || {
        let fx = cfg::build("empty-none");
        let mut a = open(&fx);
        match item(&plan(&a), 5).control {
            Kind::List { items, .. } => assert_eq!(items, ["°C", "°F"], "suffix- entries"),
            c => panic!("item 5: {c:?}"),
        }
        let choose = |index| {
            Event::Edit(Edit::Change {
                item: 5,
                choice: Choice::Entry(index),
            })
        };
        let mut out = a.handle(choose(1));
        out.extend(a.handle(choose(1)));
        out.extend(a.handle(choose(0)));
        assert_eq!(
            stores(&out),
            vec![
                (
                    "temperature_unit",
                    Value::TemperatureUnit(TemperatureUnit::Fahrenheit)
                ),
                (
                    "temperature_unit",
                    Value::TemperatureUnit(TemperatureUnit::Celsius)
                ),
            ],
            "Store list"
        );
    });
}

/// The + and − buttons step the poll interval by one and store each new
/// value. At 1, − is disabled and a press does nothing; at 60, the same
/// holds for +. With text typed, a press first stores the typed value,
/// then steps from it, unless that value is already at the limit.
#[test]
fn c_applet_app_38() {
    puron_testkit::limit("C-applet.app-38", LIMIT, || {
        let fx = cfg::build("empty-none");
        let mut a = open(&fx);
        let mut out = edit(&mut a, Edit::Plus);
        out.extend(edit(&mut a, Edit::Minus));
        out.extend(edit(&mut a, Edit::Minus));
        assert_eq!(
            stores(&out),
            [6, 5, 4].map(|v| ("poll_interval_secs", Value::U32(v))),
            "Store list"
        );
        let low = cfg::build("range-0");
        let mut a = open(&low);
        assert_eq!(field(&plan(&a)), (1, "1".into(), false, true), "at 1");
        assert_eq!(stores(&edit(&mut a, Edit::Minus)), vec![], "− at 1");
        assert_eq!(field(&plan(&a)).0, 1);
        let high = cfg::build("range-61");
        let mut a = open(&high);
        assert_eq!(field(&plan(&a)), (60, "60".into(), true, false), "at 60");
        assert_eq!(stores(&edit(&mut a, Edit::Plus)), vec![], "+ at 60");
        assert_eq!(field(&plan(&a)).0, 60);
        // Typed text is taken before the press steps: "12" then + stores
        // 12 and 13; "60" then + stores only 60.
        let fx = cfg::build("empty-none");
        let mut a = open(&fx);
        let mut out = Vec::new();
        for (text, press) in [("12", Edit::Plus), ("3", Edit::Minus), ("60", Edit::Plus)] {
            out.extend(edit(&mut a, Edit::Typed(text.into())));
            out.extend(edit(&mut a, press));
        }
        assert_eq!(
            stores(&out),
            [12, 13, 3, 2, 60].map(|v| ("poll_interval_secs", Value::U32(v))),
            "Store list, typed then pressed"
        );
        assert_eq!(
            field(&plan(&a)),
            (60, "60".into(), true, false),
            "after the presses"
        );
    });
}

/// Typed text is stored only when it is taken, by Enter or by a focus
/// loss, as the field reads it, and only when the result differs from the
/// shown value. After each one the field shows the value, not the typed
/// text.
#[test]
fn c_applet_app_39() {
    puron_testkit::limit("C-applet.app-39", LIMIT, || {
        let fx = cfg::build("empty-none");
        let mut a = open(&fx);
        let typed = [
            "12", "0", "61", " 7 ", "5.5", "+7", "7.9", "-3", "2e1", "9x", "abc", "30", "",
        ];
        let mut out = Vec::new();
        let mut last = 5;
        for (k, text) in typed.into_iter().enumerate() {
            // Every prefix of the text arrives as a `Typed` message, as
            // keystrokes would; none of them stores.
            for end in 1..=text.len() {
                let o = edit(&mut a, Edit::Typed(text[..end].to_string()));
                assert_eq!(stores(&o), vec![], "keystroke of {text:?}");
            }
            edit(&mut a, Edit::Typed(text.to_string()));
            let take = if k % 2 == 0 {
                Edit::Enter
            } else {
                Edit::FocusLost
            };
            let o = edit(&mut a, take);
            if let Some((_, Value::U32(v))) = stores(&o).last() {
                last = *v;
            }
            out.extend(o);
            assert_eq!(field(&plan(&a)).1, last.to_string(), "shown after {text:?}");
        }
        let want: Vec<_> = [12, 1, 60, 7, 5, 7, 1, 20, 9, 1, 30, 1]
            .map(|v| ("poll_interval_secs", Value::U32(v)))
            .to_vec();
        assert_eq!(stores(&out), want, "Store list");
    });
}

/// Adds write permission for the owner of `path`.
fn make_writable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = std::fs::metadata(path).unwrap().permissions();
    perms.set_mode(perms.mode() | 0o200);
    std::fs::set_permissions(path, perms).unwrap();
}

/// In a read-only settings directory, turning a switch off reports one
/// failed store, sends no engine command, keeps the switch off, leaves
/// the entry as it was and shows the notice. Once the directory is
/// writable again, the next two changes store and succeed, the first of
/// them removes the notice, and the delivery of the last one asks the
/// engine for one poll.
#[test]
fn c_applet_app_40() {
    puron_testkit::limit("C-applet.app-40", LIMIT, || {
        not_root();
        let fx = cfg::build("readonly");
        let h = handle(0);
        let mut a = open_with(&fx, &h);
        let (_watch, rx) = watch(&fx);
        assert_eq!(plan(&a).notice(), None, "no notice at Settings");
        let first = set_switch(&mut a, 10, false);
        assert_eq!(
            first,
            vec![Output::Setting {
                key: "show_decimals",
                value: Value::Bool(false),
                result: StoreResult::Failed
            }],
            "first Store failed, nothing else"
        );
        assert!(!switch_of(&plan(&a), 10), "switch shown off");
        assert_eq!(fx.entry("show_decimals"), b"true", "entry still true");
        assert_eq!(
            plan(&a).notice(),
            Some("Settings could not be saved"),
            "notice after the failed store"
        );
        // A failed store reaches no watch, so nothing is applied.
        assert!(rx.recv_timeout(Duration::from_millis(300)).is_err());
        assert!(a.settings().show_decimals, "the failed value not applied");
        // Make the settings directory and its parent writable again.
        make_writable(&fx.root.join("cosmic/io.github.elalonde.Puron"));
        make_writable(&fx.id_dir());
        let mut out = set_switch(&mut a, 10, true);
        assert_eq!(plan(&a).notice(), None, "notice gone after a stored value");
        out.extend(set_switch(&mut a, 10, false));
        assert_eq!(
            stores(&out),
            vec![
                ("show_decimals", Value::Bool(true)),
                ("show_decimals", Value::Bool(false))
            ]
        );
        assert_eq!(results(&out), vec![StoreResult::Stored; 2], "stored");
        assert_eq!(commands(&out), vec![], "no engine command at a change");
        assert_eq!(fx.entry("show_decimals"), b"false", "entry false");
        let delivered = deliver(&mut a, &rx);
        assert_eq!(commands(&delivered), vec![Command::PollNow], "its delivery");
    });
}

/// Values stored by another process reach the shown page through the
/// watch: the switch and the number field show them, and the applet
/// stores nothing in return.
#[test]
fn c_applet_app_41() {
    puron_testkit::limit("C-applet.app-41", LIMIT, || {
        let fx = cfg::build("good");
        let mut a = open(&fx);
        let (_watch, rx) = watch(&fx);
        let mut out = Vec::new();
        writer(&fx.root, "show_power", "true");
        out.extend(deliver(&mut a, &rx));
        writer(&fx.root, "poll_interval_secs", "9");
        out.extend(deliver(&mut a, &rx));
        let p = plan(&a);
        assert!(switch_of(&p, 20), "Show Power shown on");
        assert_eq!(field(&p).0, 9, "the field 9");
        assert_eq!(field(&p).1, "9", "the field's text 9");
        assert_eq!(stores(&out), vec![], "Store list");
    });
}

/// Text being typed survives a change from another process: after the
/// delivery the field still shows "3", and Enter then stores 3.
#[test]
fn c_applet_app_42() {
    puron_testkit::limit("C-applet.app-42", LIMIT, || {
        let fx = cfg::build("good");
        let mut a = open(&fx);
        let (_watch, rx) = watch(&fx);
        let mut out = edit(&mut a, Edit::Typed("3".into()));
        writer(&fx.root, "poll_interval_secs", "9");
        out.extend(deliver(&mut a, &rx));
        assert_eq!(field(&plan(&a)).1, "3", "text through the delivery");
        out.extend(edit(&mut a, Edit::Enter));
        assert_eq!(
            stores(&out),
            vec![("poll_interval_secs", Value::U32(3))],
            "Store list"
        );
    });
}

/// Set in the second process of `c_applet_app_43`.
const NO_ROOT: &str = "PURON_SETTINGS_PAGE_NO_ROOT";

/// No configuration root: the test runs again in a second process without
/// `HOME`, `XDG_CONFIG_HOME`, `FLATPAK_ID` and `HOST_XDG_CONFIG_HOME`, in
/// an empty current directory. The applet over `Config::user` starts and
/// shows the Settings page, then the switch of item 10 is turned.
/// Expects no root and no watch, the defaults shown, one store of that
/// switch that returns `Failed` with the notice, and the current
/// directory still empty: nothing is written relative to it.
#[test]
fn c_applet_app_43() {
    puron_testkit::limit("C-applet.app-43", LIMIT, || {
        if std::env::var_os(NO_ROOT).is_some() {
            assert_eq!(puron_config::user_root(), None);
            assert!(Config::user().watch(|_| {}).is_none(), "no watch");
            common::start_in_english();
            let mut a = App::new(Arc::new(H(handle(0))), Config::user(), no_programs());
            a.handle(Event::Start);
            a.handle(Event::Settings);
            assert_eq!(shown(&plan(&a)), DEFAULTS);
            let out = toggle(&mut a, 10);
            assert_eq!(results(&out), [StoreResult::Failed]);
            assert_eq!(plan(&a).notice(), Some("Settings could not be saved"));
            return;
        }
        let cwd = puron_testkit::temp_dir("spage-noroot");
        let status = puron_testkit::rerun_self("c_applet_app_43")
            .env(NO_ROOT, "1")
            .env_remove("HOME")
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("FLATPAK_ID")
            .env_remove("HOST_XDG_CONFIG_HOME")
            .current_dir(&cwd)
            .stdout(std::process::Stdio::null())
            .status()
            .expect("run the second process");
        assert!(status.success(), "the second process: {status}");
        let left: Vec<_> = std::fs::read_dir(&cwd)
            .expect("read the current directory")
            .map(|e| e.expect("entry").file_name())
            .collect();
        assert!(
            left.is_empty(),
            "written in the current directory: {left:?}"
        );
    });
}

/// Leaving the page takes typed text as a focus loss does: "Back" stores
/// it and shows the temperatures, and so does the popup closing. An
/// emptied field stores nothing, and text already taken by Enter is not
/// stored a second time when the popup closes.
#[test]
fn c_applet_app_44() {
    puron_testkit::limit("C-applet.app-44", LIMIT, || {
        let fx = cfg::build("empty-none");
        let mut a = open(&fx);
        edit(&mut a, Edit::Typed("30".to_string()));
        let out = a.handle(Event::Back);
        assert_eq!(
            out,
            vec![Output::Setting {
                key: "poll_interval_secs",
                value: Value::U32(30),
                result: StoreResult::Stored
            }],
            "typed text stored at Back"
        );
        assert_eq!(fx.entry("poll_interval_secs"), b"30", "entry 30");
        assert_eq!(a.page(), Page::Temperatures, "Back shows the temperatures");

        let fx = cfg::build("empty-none");
        let mut a = open(&fx);
        edit(&mut a, Edit::Typed("25".to_string()));
        let out = a.handle(Event::PopupClosed);
        assert_eq!(stores(&out), [("poll_interval_secs", Value::U32(25))]);
        assert_eq!(results(&out), [StoreResult::Stored], "popup closed");

        let fx = cfg::build("empty-none");
        let mut a = open(&fx);
        edit(&mut a, Edit::Typed(String::new()));
        assert_eq!(stores(&a.handle(Event::Back)), vec![], "empty text");

        let fx = cfg::build("empty-none");
        let mut a = open(&fx);
        edit(&mut a, Edit::Typed("12".to_string()));
        let out = edit(&mut a, Edit::Enter);
        assert_eq!(stores(&out), [("poll_interval_secs", Value::U32(12))]);
        assert_eq!(
            stores(&a.handle(Event::PopupClosed)),
            vec![],
            "already taken"
        );
    });
}

/// A field emptied by keystrokes stores nothing when it loses the focus.
/// The text input reports its focus loss before the click on "Back"
/// arrives, so this is the order a user who clears the field and leaves
/// produces. With 30 stored, the focus loss stores nothing and the field
/// shows 30 again, then "Back" stores nothing and shows the temperatures;
/// the popup closing in place of "Back" stores nothing either. The entry
/// stays 30 in both cases, not the 1 that an empty text reads as.
#[test]
fn c_applet_app_47() {
    puron_testkit::limit("C-applet.app-47", LIMIT, || {
        let fx = cfg::build("empty-none");
        let mut a = open(&fx);
        edit(&mut a, Edit::Typed("30".to_string()));
        let out = edit(&mut a, Edit::Enter);
        assert_eq!(stores(&out), [("poll_interval_secs", Value::U32(30))]);
        edit(&mut a, Edit::Typed("3".to_string()));
        edit(&mut a, Edit::Typed(String::new()));
        let out = edit(&mut a, Edit::FocusLost);
        assert_eq!(stores(&out), vec![], "focus loss on an empty text");
        let (value, text, _, _) = field(&plan(&a));
        assert_eq!((value, text.as_str()), (30, "30"), "field after focus loss");
        assert_eq!(
            fx.entry("poll_interval_secs"),
            b"30",
            "entry after focus loss"
        );
        assert_eq!(stores(&a.handle(Event::Back)), vec![], "Back");
        assert_eq!(fx.entry("poll_interval_secs"), b"30", "entry after Back");
        assert_eq!(a.page(), Page::Temperatures, "Back shows the temperatures");

        let fx = cfg::build("empty-none");
        let mut a = open(&fx);
        edit(&mut a, Edit::Typed("30".to_string()));
        let out = edit(&mut a, Edit::Enter);
        assert_eq!(stores(&out), [("poll_interval_secs", Value::U32(30))]);
        edit(&mut a, Edit::Typed(String::new()));
        let out = edit(&mut a, Edit::FocusLost);
        assert_eq!(stores(&out), vec![], "focus loss on an empty text");
        let out = a.handle(Event::PopupClosed);
        assert_eq!(stores(&out), vec![], "popup closed");
        assert_eq!(fx.entry("poll_interval_secs"), b"30", "entry after closing");
    });
}

/// The entry texts of list item `n` and the text of its selected entry.
fn list_of(plan: &Plan, n: usize) -> (Vec<String>, String) {
    match item(plan, n).control {
        Kind::List { items, shown } => {
            let text = items[shown].clone();
            (items, text)
        }
        c => panic!("item {n} is not a list: {c:?}"),
    }
}

/// Chooses the entry with the text `text` in list item `n`, as a click on
/// that entry would.
fn choose(a: &mut App, n: usize, text: &str) -> Vec<Output> {
    let (items, _) = list_of(&plan(a), n);
    let index = items
        .iter()
        .position(|t| t == text)
        .unwrap_or_else(|| panic!("item {n} has no entry {text:?}: {items:?}"));
    edit(
        a,
        Edit::Change {
            item: n,
            choice: Choice::Entry(index),
        },
    )
}

/// With nothing stored, the panel text size list (item 3) offers "Match
/// panel size" and 10 to 24 px, the dock list (item 4) the same with
/// "Match dock size" first, and each shows its match entry. Choosing each
/// entry of item 3 in turn, starting with the last, stores each matching
/// size under `panel_text_size` only, and choosing the shown entry again
/// stores nothing; the same in item 4 stores under `dock_text_size`.
/// After each choice the chosen list shows the choice and the other list
/// keeps its entry, and a new load reads both lists' last choice. On
/// entries that are not usable, the page shows both match entries, Back
/// stores nothing and both entries stay as they were.
#[test]
fn c_applet_app_45() {
    puron_testkit::limit("C-applet.app-45", LIMIT, || {
        let fixed = [
            "10 px", "12 px", "14 px", "16 px", "18 px", "20 px", "24 px",
        ];
        let fx = cfg::build("empty-none");
        let mut a = open(&fx);
        let p = plan(&a);
        let mut panel_items = vec!["Match panel size".to_string()];
        panel_items.extend(fixed.map(String::from));
        let mut dock_items = vec!["Match dock size".to_string()];
        dock_items.extend(fixed.map(String::from));
        assert_eq!(list_of(&p, 3), (panel_items, "Match panel size".into()));
        assert_eq!(list_of(&p, 4), (dock_items, "Match dock size".into()));

        let order = [
            TextSize::Px24,
            TextSize::MatchPanel,
            TextSize::Px10,
            TextSize::Px12,
            TextSize::Px14,
            TextSize::Px16,
            TextSize::Px18,
            TextSize::Px20,
        ];
        let panel_texts = [
            "24 px",
            "Match panel size",
            "10 px",
            "12 px",
            "14 px",
            "16 px",
            "18 px",
            "20 px",
        ];
        let mut dock_texts = panel_texts;
        dock_texts[1] = "Match dock size";
        let mut out = Vec::new();
        for text in panel_texts.into_iter().chain(["20 px"]) {
            out.extend(choose(&mut a, 3, text));
            let p = plan(&a);
            assert_eq!(list_of(&p, 3).1, text, "item 3 after {text}");
            assert_eq!(list_of(&p, 4).1, "Match dock size", "item 4 after {text}");
        }
        for text in dock_texts {
            out.extend(choose(&mut a, 4, text));
            let p = plan(&a);
            assert_eq!(list_of(&p, 4).1, text, "item 4 after {text}");
            assert_eq!(list_of(&p, 3).1, "20 px", "item 3 after {text}");
        }
        let want: Vec<(&str, Value)> = order
            .map(|t| ("panel_text_size", Value::TextSize(t)))
            .into_iter()
            .chain(order.map(|t| ("dock_text_size", Value::TextSize(t))))
            .collect();
        assert_eq!(stores(&out), want, "Store list");
        assert_eq!(results(&out), vec![StoreResult::Stored; 16], "each stored");
        let loaded = Config::new(&fx.root).load();
        assert_eq!(loaded.settings.panel_text_size, TextSize::Px20, "Load");
        assert_eq!(loaded.settings.dock_text_size, TextSize::Px20, "Load");

        let bad = cfg::build("empty-none");
        cfg::write(&bad.id_dir().join("panel_text_size"), b"Default");
        cfg::write(&bad.id_dir().join("dock_text_size"), b"24");
        let before = bad.tree();
        let mut a = open(&bad);
        let p = plan(&a);
        assert_eq!(list_of(&p, 3).1, "Match panel size", "unusable panel");
        assert_eq!(list_of(&p, 4).1, "Match dock size", "unusable dock");
        let out = a.handle(Event::Back);
        assert_eq!(stores(&out), vec![], "Store list at Back");
        assert_eq!(bad.tree(), before, "entries unchanged");
    });
}

/// The page's place among the popup's pages, on the defaults with the
/// pinned list P5. After Start and a first snapshot, Settings shows the
/// page and launches, commands and stores nothing. A snapshot that
/// rebuilds the temperatures and a delivery that hides the voltages keep
/// the page: the layout is computed, not drawn. Back shows the
/// temperatures with the latest layout; Settings and then Popup opened
/// show the temperatures again.
#[test]
fn c_applet_app_46() {
    puron_testkit::limit("C-applet.app-46", LIMIT, || {
        common::start_in_english();
        let fx = cfg::build("p5");
        let mut a = app(&fx.root, &handle(0));
        a.handle(Event::Start);
        a.handle(Event::Snapshot(rebuild("S1")));
        let out = a.handle(Event::Settings);
        assert_eq!(a.page(), Page::Settings);
        assert!(View::of(&a).settings_page.is_some(), "the Settings plan");
        assert!(
            !out.iter().any(|o| matches!(o, Output::Launch(..))),
            "no launch: {out:?}"
        );
        assert_eq!(commands(&out), vec![], "no engine command");
        assert_eq!(stores(&out), vec![], "no Store");

        let out = a.handle(Event::Snapshot(rebuild("S3")));
        let built = out
            .iter()
            .find_map(|o| match o {
                Output::Layout { menu, .. } => Some(menu.clone()),
                _ => None,
            })
            .expect("a layout for S3");
        assert_eq!(built.update, Update::Rebuild, "S3 rebuilds");
        assert_eq!(a.page(), Page::Settings, "after S3");
        let v = View::of(&a);
        assert!(v.settings_page.is_some(), "the page stays drawn after S3");
        assert_eq!(a.menu().map(|m| m.key.clone()), Some(built.key.clone()));

        let d = delivery(&a, &["show_voltage"], |s| s.show_voltage = false);
        a.handle(d);
        assert_eq!(a.page(), Page::Settings, "after the delivery");
        assert!(View::of(&a).settings_page.is_some());

        a.handle(Event::Back);
        assert_eq!(a.page(), Page::Temperatures, "after Back");
        let v = View::of(&a);
        assert!(v.settings_page.is_none());
        assert_eq!(v.menu.as_ref(), a.menu(), "the latest layout drawn");
        assert!(v.menu.is_some());

        a.handle(Event::Settings);
        a.handle(Event::PopupOpened);
        assert_eq!(a.page(), Page::Temperatures, "after Popup opened");
    });
}

/// What the Defaults card shows now.
fn row(a: &App) -> DefaultsRow {
    a.settings_input().defaults
}

/// Switch outputs among an event's outputs, in order.
fn switches(out: &[Output]) -> Vec<bool> {
    out.iter()
        .filter_map(|o| match o {
            Output::Switch(on) => Some(*on),
            _ => None,
        })
        .collect()
}

/// The number of panel outputs among an event's outputs.
fn panels(out: &[Output]) -> usize {
    out.iter().filter(|o| matches!(o, Output::Panel(_))).count()
}

/// The number of stores of the pinned list among an event's outputs.
fn pin_stores(out: &[Output]) -> usize {
    out.iter()
        .filter(|o| matches!(o, Output::Store(..)))
        .count()
}

/// Sets the permission bits of `path` to `mode`.
fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// "Restore…" takes the typed interval first and then asks; the question
/// stays through a change reported by the watch, and "Cancel", "Back",
/// the popup closing and each new showing of the page put the row back.
/// From the good settings with 30 typed, the first "Restore…" stores the
/// interval 30 and nothing else, and no answer but "Cancel" or leaving
/// is given, so every entry stays as it was after that store.
#[test]
fn c_applet_app_49() {
    puron_testkit::limit("C-applet.app-49", LIMIT, || {
        let fx = cfg::build("good");
        let mut a = open(&fx);
        assert_eq!(row(&a), DefaultsRow::Idle, "at Settings");
        let mut out = edit(&mut a, Edit::Typed("30".into()));
        out.extend(edit(&mut a, Edit::RestoreAsked));
        assert_eq!(
            stores(&out),
            vec![("poll_interval_secs", Value::U32(30))],
            "the typed interval stored first"
        );
        assert_eq!(row(&a), DefaultsRow::Asking, "after Restore asked");
        let tree = fx.tree();
        let d = delivery(&a, &["show_voltage"], |s| s.show_voltage = false);
        out.extend(a.handle(d));
        assert_eq!(row(&a), DefaultsRow::Asking, "kept at the delivery");
        out.extend(edit(&mut a, Edit::RestoreCancelled));
        assert_eq!(row(&a), DefaultsRow::Idle, "after Restore cancelled");
        assert_eq!(fx.tree(), tree, "nothing reset at Restore cancelled");
        out.extend(edit(&mut a, Edit::RestoreAsked));
        assert_eq!(row(&a), DefaultsRow::Asking);
        out.extend(a.handle(Event::Back));
        assert_eq!(row(&a), DefaultsRow::Idle, "after Back");
        out.extend(a.handle(Event::Settings));
        assert_eq!(row(&a), DefaultsRow::Idle, "after Settings");
        out.extend(edit(&mut a, Edit::RestoreAsked));
        assert_eq!(row(&a), DefaultsRow::Asking);
        out.extend(a.handle(Event::PopupClosed));
        assert_eq!(row(&a), DefaultsRow::Idle, "after Popup closed");
        out.extend(a.handle(Event::Settings));
        assert_eq!(row(&a), DefaultsRow::Idle, "after the last Settings");
        assert_eq!(fx.tree(), tree, "no reset");
        assert_eq!(
            stores(&out),
            vec![("poll_interval_secs", Value::U32(30))],
            "no other store"
        );
        assert_eq!(pin_stores(&out), 0, "no store of the pinned list");
    });
}

/// Set in the second process of `c_applet_app_50`: the configuration root
/// to load.
const RESET_ROOT: &str = "PURON_RESET_ROOT";

/// The good settings, with two more files that are not settings, reset
/// from the page after 12 was typed: in the same event the page shows
/// every default with no typed text, no notice and the text that the
/// defaults were restored, and stays the Settings page. No entry of a
/// setting is left, the two other files keep their bytes, and a load in a
/// new process gives every default, no pinned list and no problem.
#[test]
fn c_applet_app_50() {
    puron_testkit::limit("C-applet.app-50", LIMIT, || {
        if let Some(root) = std::env::var_os(RESET_ROOT) {
            let loaded = Config::new(Path::new(&root)).load();
            assert_eq!(loaded.settings, Settings::default(), "defaults");
            assert_eq!(loaded.settings.pinned, None, "no pinned list");
            assert_eq!(loaded.problems, vec![], "no problem");
            return;
        }
        let fx = cfg::build("good");
        let others: [(&str, &[u8]); 2] = [
            ("row_sources", b"[(\"a\", \"b\")]"),
            ("group_temperature", b"true"),
        ];
        for (name, bytes) in others {
            cfg::write(&fx.id_dir().join(name), bytes);
        }
        let mut a = open(&fx);
        edit(&mut a, Edit::Typed("12".into()));
        edit(&mut a, Edit::RestoreAsked);
        let out = edit(&mut a, Edit::RestoreConfirmed);
        assert_eq!(commands(&out), vec![], "no engine command");
        let input = a.settings_input();
        assert_eq!(input.values, Settings::default(), "the page shows defaults");
        assert_eq!(input.typed, None, "no typed text");
        assert!(!input.notice, "no notice");
        assert_eq!(input.defaults, DefaultsRow::Done, "the done text");
        assert_eq!(a.page(), Page::Settings, "the page stays");
        for key in puron_config::KEYS {
            assert!(!fx.id_dir().join(key).exists(), "{key} left");
        }
        for (name, bytes) in others {
            assert_eq!(fx.entry(name), bytes, "{name} changed");
        }
        let status = puron_testkit::rerun_self("c_applet_app_50")
            .env(RESET_ROOT, &fx.root)
            .stdout(std::process::Stdio::null())
            .status()
            .expect("run the second process");
        assert!(status.success(), "the load in a new process: {status}");
    });
}

/// After a failed store of the pinned list, a reset puts the pins back as
/// on a new install. The good settings with two pins start and get the
/// captured readings; with the settings directory read-only, a click
/// fails to store, then the directory is writable again. In the event of
/// "Restore" the list becomes the new-install pins of the rows shown, one
/// panel is built from it, nothing is stored and no store is pending, and
/// the settings hold no pinned list. The next snapshot stores nothing; a
/// click then stores its list.
#[test]
fn c_applet_app_51() {
    puron_testkit::limit("C-applet.app-51", LIMIT, || {
        let fx = cfg::build("good-p5");
        let mut a = app(&fx.root, &handle(0));
        a.handle(Event::Start);
        let snap = capture();
        a.handle(Event::Snapshot(snap.clone()));
        let p5 = pins("P5");
        assert_eq!(a.pinned(), p5, "the stored pins");
        let (dir, file) = (fx.id_dir(), fx.id_dir().join("pinned"));
        set_mode(&file, 0o400);
        set_mode(&dir, 0o500);
        let out = a.handle(Event::PinClick(p5[0].clone()));
        assert!(
            out.contains(&Output::Store(vec![p5[1].clone()], StoreResult::Failed)),
            "the failed store: {out:?}"
        );
        assert!(a.store_pending(), "a store pending");
        set_mode(&dir, 0o700);
        set_mode(&file, 0o600);
        let want = puron_core::menu::shown(&snap.readings, a.settings()).new_install_pins();
        let out = edit(&mut a, Edit::RestoreConfirmed);
        assert_eq!(a.pin_phase(), PinPhase::NewInstall, "a new install");
        assert_eq!(a.pinned(), want, "the new-install pins");
        assert_eq!(panels(&out), 1, "one panel");
        let p = panel_of(&out).expect("the panel");
        assert_eq!(p, *a.panel(), "the panel held");
        assert_eq!(pin_stores(&out), 0, "no store of the pinned list");
        assert!(!a.store_pending(), "no store pending");
        assert_eq!(a.settings().pinned, None, "no pinned list in the settings");
        assert_eq!(commands(&out), vec![], "no engine command");
        let out = a.handle(Event::Snapshot(snap));
        assert_eq!(pin_stores(&out), 0, "no store at the next snapshot");
        let out = a.handle(Event::PinClick(p5[0].clone()));
        let mut list = want.clone();
        list.push(p5[0].clone());
        assert_eq!(
            out.iter()
                .filter_map(|o| match o {
                    Output::Store(l, r) => Some((l.clone(), *r)),
                    _ => None,
                })
                .collect::<Vec<_>>(),
            vec![(list.clone(), StoreResult::Stored)],
            "the click stores its list"
        );
        assert_eq!(Config::new(&fx.root).load().settings.pinned, Some(list));
    });
}

/// The six provider switches of a settings record.
fn provider_fields(s: &Settings) -> [bool; 6] {
    [
        s.provider_lm_sensors,
        s.provider_liquidctl,
        s.provider_nvidia,
        s.provider_udisks2,
        s.provider_nvme,
        s.provider_lm_sensors_drives,
    ]
}

/// Starts an applet on the fixture `name`, resets from the page, and hands
/// it the watch's reports of the removals: with `each`, one per removed
/// entry in the order the reset removes them, each with the settings
/// loaded after that removal (taken from a second copy of the fixture);
/// else one that names every key with the settings loaded after the
/// reset. Returns the settings at start, the outputs of the reset and
/// those of the reports.
fn reset_and_deliver(name: &str, each: bool) -> (Settings, Vec<Output>, Vec<Output>) {
    let fx = cfg::build(name);
    let mut a = open(&fx);
    let start = a.settings().clone();
    let reset = edit(&mut a, Edit::RestoreConfirmed);
    // The reports below stand for removals that the reset made, so it must
    // have made them.
    for key in puron_config::KEYS {
        assert!(!fx.id_dir().join(key).exists(), "{name}: {key} left");
    }
    let mut out = Vec::new();
    if each {
        let copy = cfg::build(name);
        for key in RESET_ORDER {
            let _ = std::fs::remove_file(copy.id_dir().join(key));
            let loaded = Config::new(&copy.root).load();
            out.extend(a.handle(Event::Delivery(Delivery {
                keys: vec![key],
                loaded,
            })));
        }
    } else {
        let loaded = Config::new(&fx.root).load();
        out.extend(a.handle(Event::Delivery(Delivery {
            keys: puron_config::KEYS.to_vec(),
            loaded,
        })));
    }
    (start, reset, out)
}

/// Checks the engine's work over a reset of the good settings and its
/// reports: nothing in the reset's own event; over the reports, each
/// provider switch moves once from its good value to its default, the
/// interval is set once to 5 and diagnostic logging is switched off once.
/// Over the empty fixtures the reset and its reports send nothing.
fn check_applied_once(each: bool) {
    let (start, reset, out) = reset_and_deliver("good", each);
    assert_eq!(commands(&reset), vec![], "no engine command at Restore");
    let defaults = provider_fields(&Settings::default());
    let mut records = vec![provider_fields(&start)];
    let mut intervals = Vec::new();
    for c in commands(&out) {
        match c {
            Command::SetProviders(s) => records.push(provider_fields(&s)),
            Command::SetInterval(n) => intervals.push(n),
            _ => {}
        }
    }
    for i in 0..6 {
        let changes = records.windows(2).filter(|w| w[0][i] != w[1][i]).count();
        assert_eq!(changes, 1, "provider switch {i} over {records:?}");
        assert_ne!(records[0][i], defaults[i], "provider switch {i} at start");
        assert_eq!(
            records.last().unwrap()[i],
            defaults[i],
            "provider switch {i}"
        );
    }
    assert_eq!(intervals, vec![5], "the interval set once");
    assert_eq!(switches(&out), vec![false], "logging switched off once");
    for name in ["empty-none", "empty-cosmic"] {
        let (_, reset, out) = reset_and_deliver(name, each);
        assert_eq!(commands(&reset), vec![], "{name}: no command at Restore");
        assert_eq!(commands(&out), vec![], "{name}: no command at all");
    }
}

/// A reset whose removals the watch reports in one delivery naming every
/// key applies each setting once.
#[test]
fn c_applet_app_52__one() {
    puron_testkit::limit("C-applet.app-52", LIMIT, || check_applied_once(false));
}

/// A reset whose removals the watch reports one by one, each with the
/// settings of that moment, applies each setting once.
#[test]
fn c_applet_app_52__each() {
    puron_testkit::limit("C-applet.app-52", LIMIT, || check_applied_once(true));
}

/// A new install whose default temperature line read 1234.0 and then
/// 40.0 has a box of four digits, which the box memory keeps. A reset
/// starts the box again: the panel built in the reset's event gives that
/// pin the usual three digits of a temperature.
#[test]
fn c_applet_app_53() {
    puron_testkit::limit("C-applet.app-53", LIMIT, || {
        let fx = cfg::build("empty-none");
        let mut a = open(&fx);
        let pin = puron_core::menu::shown(&capture().readings, a.settings())
            .new_install_pins()
            .into_iter()
            .find(|p| p.starts_with("temperature/"))
            .expect("a default temperature line");
        let key = pin.splitn(3, '/').nth(2).unwrap().to_string();
        let reading = |value: f64| {
            let mut s = capture();
            let r = s
                .readings
                .iter_mut()
                .find(|r| r.key == key)
                .expect("its reading");
            r.value = Some(value);
            s
        };
        a.handle(Event::Snapshot(reading(1234.0)));
        let out = a.handle(Event::Snapshot(reading(40.0)));
        let held = panel_of(&out)
            .expect("a panel")
            .state
            .boxes
            .get(&pin)
            .copied();
        assert_eq!(held, Some(4), "the box kept its four digits");
        let out = edit(&mut a, Edit::RestoreConfirmed);
        let p = panel_of(&out).expect("a panel at Restore");
        assert_eq!(
            p.state.boxes.get(&pin).copied(),
            Some(3),
            "the box starts again"
        );
    });
}

/// A reset in a read-only settings directory fails: the page shows the
/// notice and the row with no done text, every entry keeps its bytes,
/// the pins stay and the engine gets nothing. Once the directory is
/// writable again, a second reset succeeds, the notice goes and the done
/// text shows.
#[test]
fn c_applet_app_54() {
    puron_testkit::limit("C-applet.app-54", LIMIT, || {
        not_root();
        let fx = cfg::build("readonly");
        let mut a = open(&fx);
        let tree = fx.tree();
        let (pinned, phase) = (a.pinned().to_vec(), a.pin_phase());
        edit(&mut a, Edit::RestoreAsked);
        let out = edit(&mut a, Edit::RestoreConfirmed);
        assert!(a.settings_input().notice, "the notice");
        assert_eq!(row(&a), DefaultsRow::Idle, "the row, not the done text");
        assert_eq!(fx.tree(), tree, "every entry unchanged");
        assert_eq!((a.pinned(), a.pin_phase()), (&pinned[..], phase), "pins");
        assert_eq!(commands(&out), vec![], "no engine command");
        assert!(
            !out.contains(&Output::Diag("pinned-store-failed")),
            "{out:?}"
        );
        make_writable(&fx.root.join("cosmic/io.github.elalonde.Puron"));
        make_writable(&fx.id_dir());
        edit(&mut a, Edit::RestoreAsked);
        edit(&mut a, Edit::RestoreConfirmed);
        assert!(!a.settings_input().notice, "no notice after the reset");
        assert_eq!(row(&a), DefaultsRow::Done, "the done text");
        assert!(
            !fx.id_dir().join("show_decimals").exists(),
            "entries removed"
        );
    });
}

/// The done text stays through a snapshot and a change reported by the
/// watch, and goes when the page is left: after "Back" and the page shown
/// again, and after the popup closed and the page shown again, the row
/// shows again. "Restore…" from the done text asks again.
#[test]
fn c_applet_app_55() {
    puron_testkit::limit("C-applet.app-55", LIMIT, || {
        let fx = cfg::build("good");
        let mut a = open(&fx);
        let done = |a: &mut App| {
            edit(a, Edit::RestoreAsked);
            edit(a, Edit::RestoreConfirmed);
            assert_eq!(row(a), DefaultsRow::Done, "the done text");
        };
        done(&mut a);
        a.handle(Event::Snapshot(capture()));
        assert_eq!(row(&a), DefaultsRow::Done, "kept at the snapshot");
        let d = delivery(&a, &["show_voltage"], |s| s.show_voltage = true);
        a.handle(d);
        assert_eq!(row(&a), DefaultsRow::Done, "kept at the delivery");
        a.handle(Event::Back);
        assert_eq!(row(&a), DefaultsRow::Idle, "after Back");
        a.handle(Event::Settings);
        assert_eq!(row(&a), DefaultsRow::Idle, "after Back and Settings");
        done(&mut a);
        a.handle(Event::PopupClosed);
        assert_eq!(row(&a), DefaultsRow::Idle, "after Popup closed");
        a.handle(Event::Settings);
        assert_eq!(
            row(&a),
            DefaultsRow::Idle,
            "after Popup closed and Settings"
        );
        done(&mut a);
        edit(&mut a, Edit::RestoreAsked);
        assert_eq!(row(&a), DefaultsRow::Asking, "asked from the done text");
    });
}
