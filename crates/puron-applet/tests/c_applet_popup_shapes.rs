//! Tests of the shapes that the popup's three pages share: the thin
//! dividers between the rows of a card, which start at the rows' text and
//! stop short of the card's right edge; the chip behind a temperature that
//! runs warm or hot, and the grey of a missing value; the small rounded
//! button "Back"; the space that parts two sections, with one line left
//! above "Settings" and "About"; and those two as buttons side by side.
//! Each test must finish within 5 seconds (`puron_testkit::limit`).
//!
//! The plan tests read the plans without a display. The layout tests draw
//! a page in iced's headless test simulator, find widgets by the IDs that
//! the views give them, and compare their rectangles in logical pixels
//! with a tolerance of half a pixel. The readings come from the fixtures
//! under crates/puron-testkit/fixtures/raw/ (drives.json, heat.json,
//! capture.json, pins.json); the About page is that of version 1.6.0 on
//! the Debian package with the source set `all`, and the Settings page
//! that of the `good` settings fixture.
#![allow(non_snake_case)]

mod common;

use std::collections::BTreeMap;

use cosmic::applet::cosmic_panel_config::PanelSize;
use cosmic::applet::{Context, Size as AppletSize};
use cosmic::iced::border::Radius;
use cosmic::iced::{Background, Rectangle, Size};
use cosmic::widget::{container, Id};
use cosmic::Theme;
use iced_test::{selector, Simulator};
use puron_applet::about::{self, Package, Place, Source};
use puron_applet::look::{self, Role};
use puron_applet::panel;
use puron_applet::popup::{self, Drawn, Plan, SeparatorLook};
use puron_applet::settings;
use puron_config::Config;
use puron_core::menu::{self, Menu, Report};
use puron_core::rows::RawReading;
use puron_core::settings::{Settings, TemperatureUnit};
use puron_testkit::cfg;

const LIMIT: u64 = 5;
/// The tolerance in px of the checks that compare edges.
const TOL: f32 = 0.5;
/// The popup's height limit.
const HEIGHT: f32 = 1000.0;
/// The narrowest and the widest popup.
const WIDTHS: [f32; 2] = [popup::WIDTH, popup::MAX_WIDTH];

/// The source set `all`, in the page's order.
const ALL: [Source; 5] = [
    Source::Available(12),
    Source::Available(2),
    Source::NotAvailable,
    Source::Available(1),
    Source::NotAvailable,
];

/// The icon size in px that libcosmic gives for panel size M.
fn icon_size() -> u16 {
    panel::icon_size(&Context {
        size: AppletSize::PanelSize(PanelSize::M),
        ..Context::default()
    })
}

fn raw(name: &str) -> String {
    std::fs::read_to_string(puron_testkit::fixture("raw", name)).expect("read fixture")
}

/// The reading set `set` of the fixture `file`.
fn readings(file: &str, set: &str) -> Vec<RawReading> {
    let mut sets = puron_testkit::raw_sets(file, |r: &mut RawReading, v| r.value = Some(v));
    sets.remove(set)
        .unwrap_or_else(|| panic!("set {set} of {file}"))
}

fn capture() -> Vec<RawReading> {
    serde_json::from_str(&raw("capture.json")).expect("parse capture.json")
}

/// The pinned list `P1` of `pins.json`.
fn p1() -> Vec<String> {
    let sets: BTreeMap<String, serde_json::Value> =
        serde_json::from_str(&raw("pins.json")).expect("parse pins.json");
    serde_json::from_value(sets["P1"].clone()).expect("P1")
}

/// The layout of `raw` under `settings`, with lm-sensors answered and the
/// older pins `waiting` waiting for it.
fn lay(raw: &[RawReading], settings: &Settings, waiting: &[String]) -> Menu {
    let shown = menu::shown(raw, settings);
    menu::menu_with(&shown, settings, Report::Answered, None, false, waiting)
}

fn plan_of(menu: &Menu, pins: &[String]) -> Plan {
    popup::plan(menu, pins, icon_size())
}

fn fahrenheit() -> Settings {
    Settings {
        temperature_unit: TemperatureUnit::Fahrenheit,
        ..Settings::default()
    }
}

/// The plan of the drive set `example` in Fahrenheit with the pins of a
/// new install: a CPU group of seven lines, one drive of four, a Wi-Fi
/// card, a fan and a voltage, each in a card of its own.
fn example_plan() -> Plan {
    let raw = readings("drives.json", "example");
    let s = fahrenheit();
    let shown = menu::shown(&raw, &s);
    let m = menu::menu(&shown, &s, Report::Answered, None, false);
    plan_of(&m, &shown.new_install_pins())
}

/// The captured readings with the pins `P1`.
fn capture_plan() -> Plan {
    plan_of(&lay(&capture(), &Settings::default(), &[]), &p1())
}

/// The popup with no readings at all, which shows the message.
fn message_plan() -> Plan {
    plan_of(&lay(&[], &Settings::default(), &[]), &[])
}

fn about_plan() -> about::Plan {
    common::start_in_english();
    about::plan(&about::Input {
        version: "1.6.0".to_string(),
        package: Package::Deb,
        sources: ALL,
    })
}

/// The Settings plan of the `good` fixture on the Debian package with the
/// source set `all`.
fn settings_plan() -> settings::Plan {
    common::start_in_english();
    let fx = cfg::build("good");
    let values = Config::new(&fx.root).load().settings;
    settings::plan(&settings::Input {
        values: values.clone(),
        applied: values,
        typed: None,
        notice: false,
        defaults: settings::DefaultsRow::Idle,
        sources: ALL,
        drive_count: 0,
        package: Package::Deb,
    })
}

type Sim<'a, M> = Simulator<'a, M, Theme, cosmic::Renderer>;

/// A simulator that draws `content` in a popup `width` px wide, with the
/// ID `root` on the whole of it.
fn sim<'a, M: Clone + 'a>(content: cosmic::Element<'a, M>, width: f32) -> Sim<'a, M> {
    let root = container(content).id(Id::new("root"));
    Simulator::with_size(Default::default(), Size::new(width, HEIGHT), root)
}

fn rect<M: Clone>(s: &mut Sim<'_, M>, id: Id) -> Rectangle {
    s.find(selector::id(id.clone()))
        .unwrap_or_else(|e| panic!("find {id:?}: {e:?}"))
        .bounds()
}

/// Whether the page holds a widget with the ID `id`.
fn has<M: Clone>(s: &mut Sim<'_, M>, id: Id) -> bool {
    s.find(selector::id(id)).is_ok()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= TOL
}

fn right(r: &Rectangle) -> f32 {
    r.x + r.width
}

fn bottom(r: &Rectangle) -> f32 {
    r.y + r.height
}

/// The ID of the `k`-th divider of the card named `card`.
fn divider_id(card: &str, k: usize) -> Id {
    Id::new(format!("{card}-divider-{k}"))
}

/// Checks the dividers of the card named `card` on a page drawn `width`
/// px wide, whose rows have the rectangles `rows` in order: one between
/// each two rows and no other, each 1 px high, between its two rows,
/// starting `left` px right of the card's left edge and ending 12 px left
/// of its right edge. Returns the left edge of each divider.
fn check_dividers<M: Clone>(
    s: &mut Sim<'_, M>,
    width: f32,
    card: &str,
    rows: &[Rectangle],
    left: f32,
) -> Vec<f32> {
    let area = rect(s, Id::new(card.to_string()));
    let mut edges = Vec::new();
    for k in 1..rows.len() {
        let d = rect(s, divider_id(card, k));
        let what = format!("width {width}: {card} divider {k} {d:?}");
        assert!(near(d.height, 1.0), "{what} is not 1 px high");
        assert!(
            d.y >= bottom(&rows[k - 1]) && bottom(&d) <= rows[k].y,
            "{what} not between rows {:?} and {:?}",
            rows[k - 1],
            rows[k]
        );
        assert!(
            near(right(&d), right(&area) - 12.0),
            "{what} does not end 12 px inside {area:?}"
        );
        assert!(
            near(d.x - area.x, left),
            "{what} does not start {left} px inside {area:?}"
        );
        edges.push(d.x);
    }
    assert!(
        !has(s, divider_id(card, rows.len().max(1))),
        "width {width}: {card} has a divider below its last row"
    );
    edges
}

/// The drive set `example`, the Settings page and the About page, each
/// drawn at the narrowest and the widest popup: each card of n rows has
/// n − 1 dividers and no other, each 1 px high and between its two rows,
/// ending 12 px left of the card's right edge. On the temperatures each
/// starts 28 px right of the card's left edge, where the name of the line
/// above it starts; on the Settings and About cards 14 px right of it, at
/// the labels. The CPU's card of seven lines has six dividers and the
/// fan's card of one line none.
#[test]
fn c_applet_popup_58__readings() {
    puron_testkit::limit("C-applet.popup-58", LIMIT, || {
        common::start_in_english();
        let plan = example_plan();
        let mut cards: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (i, e) in plan.entries.iter().enumerate() {
            if let Drawn::Line(l) = e {
                cards.entry(l.card).or_default().push(i);
            }
        }
        assert_eq!(cards[&1].len(), 7, "lines of the CPU's card");
        assert_eq!(cards[&4].len(), 1, "lines of the fan's card");
        for width in WIDTHS {
            let mut s = sim(popup::view(&plan), width);
            let mut count = BTreeMap::new();
            for (n, lines) in &cards {
                let rows: Vec<Rectangle> = lines
                    .iter()
                    .map(|i| rect(&mut s, popup::entry_id(*i)))
                    .collect();
                let card = format!("card-{n}");
                let edges = check_dividers(&mut s, width, &card, &rows, 28.0);
                for (k, x) in edges.iter().enumerate() {
                    let name = rect(&mut s, popup::element_id(lines[k], "name"));
                    assert!(
                        near(*x, name.x),
                        "width {width}: {card} divider {} at {x}, name above at {}",
                        k + 1,
                        name.x
                    );
                }
                count.insert(*n, edges.len());
            }
            assert_eq!(count[&1], 6, "width {width}: dividers of the CPU's card");
            assert_eq!(count[&4], 0, "width {width}: dividers of the fan's card");
        }
    });
}

/// The five cards of the Settings page, twenty items in all, drawn at the
/// narrowest and the widest popup: each card of n rows has n − 1 dividers
/// and no other, each 1 px high and between its two rows, starting 14 px
/// right of the card's left edge, at the labels, and ending 12 px left of
/// its right edge.
#[test]
fn c_applet_popup_58__settings() {
    puron_testkit::limit("C-applet.popup-58", LIMIT, || {
        let plan = settings_plan();
        for width in WIDTHS {
            let mut s = sim(settings::view(&plan), width);
            let mut n = 0;
            for (k, sec) in plan.sections().iter().enumerate() {
                let rows: Vec<Rectangle> = sec
                    .items
                    .iter()
                    .map(|item| {
                        n += 1;
                        let name = settings::item_name(item.number);
                        rect(&mut s, settings::id(format!("item-{name}")))
                    })
                    .collect();
                check_dividers(&mut s, width, &format!("card-{}", k + 1), &rows, 14.0);
            }
            assert_eq!(n, 21, "items");
        }
    });
}

/// The three cards of the About page, the facts, the sources and the
/// links, of three, five and four rows, drawn at the narrowest and the
/// widest popup: each card of n rows has n − 1 dividers and no other,
/// each 1 px high and between its two rows, starting 14 px right of the
/// card's left edge, at the labels, and ending 12 px left of its right
/// edge.
#[test]
fn c_applet_popup_58__about() {
    puron_testkit::limit("C-applet.popup-58", LIMIT, || {
        let plan = about_plan();
        for width in WIDTHS {
            let mut s = sim(about::view(&plan), width);
            for (place, card, want) in [
                (Place::CardFacts, "card-facts", 3),
                (Place::CardSources, "card-sources", 5),
                (Place::CardLinks, "card-links", 4),
            ] {
                let rows: Vec<Rectangle> = plan
                    .looks
                    .iter()
                    .enumerate()
                    .filter(|(_, l)| l.place == place)
                    .map(|(i, _)| rect(&mut s, popup::entry_id(i)))
                    .collect();
                assert_eq!(rows.len(), want, "rows of {card}");
                check_dividers(&mut s, width, card, &rows, 14.0);
            }
        }
    });
}

/// The line of the reading of `raw` named `name`, whose identity ends
/// with the reading's key.
fn line_of<'a>(plan: &'a Plan, raw: &[RawReading], name: &str) -> &'a popup::Line {
    let r = raw
        .iter()
        .find(|r| r.name.as_deref() == Some(name))
        .unwrap_or_else(|| panic!("reading {name}"));
    line_by(plan, |l| l.identity.ends_with(&r.key), name)
}

/// The first line of `plan` for which `pick` holds.
fn line_by<'a>(plan: &'a Plan, pick: impl Fn(&popup::Line) -> bool, what: &str) -> &'a popup::Line {
    plan.entries
        .iter()
        .find_map(|e| match e {
            Drawn::Line(l) if pick(l) => Some(l),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no line {what}"))
}

/// Set `limits` of heat.json in Celsius: a value is on a chip exactly when
/// it runs warm or hot, so in each group of six lines all but the first,
/// the four Maximum lines, `e1` and `m1`, and not `o1`. Set `edge` with
/// the CPU pin waiting: a reading with no value, also one that lm-sensors
/// reports as -1, shows "N/A" in grey with no chip; the hot core and the
/// CPU's Maximum line are on red chips; the warning sign of the waiting
/// line and the fan, voltage and power values keep the normal color, with
/// no chip.
#[test]
fn c_applet_popup_59__plan() {
    puron_testkit::limit("C-applet.popup-59", LIMIT, || {
        common::start_in_english();
        let raw = readings("heat.json", "limits");
        let plan = plan_of(&lay(&raw, &Settings::default(), &[]), &[]);
        for names in [
            ["Core 0", "Core 1", "Core 2", "Core 3", "Core 4", "Core 5"],
            ["g1", "g2", "g3", "g4", "g5", "g6"],
            ["d1", "d2", "d3", "d4", "d5", "d6"],
            ["w1", "w2", "w3", "w4", "w5", "w6"],
        ] {
            let chips: Vec<bool> = names.iter().map(|n| line_of(&plan, &raw, n).chip).collect();
            assert_eq!(chips, [false, true, true, true, true, true], "{names:?}");
        }
        for id in [
            "@maximum/cpu",
            "@maximum/lm-sensors/amdgpu-pci-0300",
            "@maximum/lm-sensors/nvme-pci-0100",
            "@maximum/lm-sensors/iwlwifi_1-virtual-0",
        ] {
            assert!(line_by(&plan, |l| l.identity == id, id).chip, "{id}");
        }
        assert!(line_of(&plan, &raw, "e1").chip, "e1");
        assert!(line_of(&plan, &raw, "m1").chip, "m1");
        assert!(!line_of(&plan, &raw, "o1").chip, "o1");
        for e in &plan.entries {
            if let Drawn::Line(l) = e {
                let warm = matches!(l.value_role, Role::Warning | Role::Destructive);
                assert_eq!(l.chip, warm, "{} {:?}", l.text, l.value_role);
            }
        }

        let raw = readings("heat.json", "edge");
        let waiting = ["@cpu".to_string()];
        let plan = plan_of(&lay(&raw, &Settings::default(), &waiting), &waiting);
        let look = |l: &popup::Line| (l.value.clone(), l.value_role, l.chip);
        let na = ("N/A".to_string(), Role::Muted, false);
        assert_eq!(look(line_of(&plan, &raw, "Core 0")), na, "Core 0");
        assert_eq!(look(line_of(&plan, &raw, "d1")), na, "d1");
        let core1 = line_of(&plan, &raw, "Core 1");
        assert_eq!((core1.value_role, core1.chip), (Role::Destructive, true));
        let max = line_by(&plan, |l| l.identity == "@maximum/cpu", "@maximum/cpu");
        assert_eq!((max.value_role, max.chip), (Role::Destructive, true));
        let wait = line_by(&plan, |l| l.identity == "@cpu", "@cpu");
        assert_eq!(look(wait), ("⚠".to_string(), Role::Default, false));
        for name in ["f", "v", "p"] {
            let l = line_of(&plan, &raw, name);
            assert_eq!((l.value_role, l.chip), (Role::Default, false), "{name}");
        }
    });
}

/// The chip of a warm and of a hot value under libcosmic's built-in dark
/// and light themes: its background is the value's color at alpha 0.15 in
/// both themes, its corner radius the theme's small radius, and the warm
/// and the hot chip differ in color.
#[test]
fn c_applet_popup_59__style() {
    puron_testkit::limit("C-applet.popup-59", LIMIT, || {
        for theme in [Theme::dark(), Theme::light()] {
            let mut backgrounds = Vec::new();
            for role in [Role::Warning, Role::Destructive] {
                let style = look::chip(role, &theme);
                let Some(Background::Color(got)) = style.background else {
                    panic!("{role:?}: background {:?}", style.background)
                };
                let want = look::color(role, &theme).expect("a color");
                assert!(
                    (got.r - want.r).abs() < 1e-6
                        && (got.g - want.g).abs() < 1e-6
                        && (got.b - want.b).abs() < 1e-6
                        && (got.a - 0.15).abs() <= 0.001,
                    "{role:?}: {got:?} against {want:?} at 0.15"
                );
                assert_eq!(
                    style.border.radius,
                    Radius::from(theme.cosmic().radius_s()),
                    "{role:?}"
                );
                backgrounds.push(got);
            }
            assert_ne!(backgrounds[0], backgrounds[1], "warm and hot chips alike");
        }
    });
}

/// Set `limits` of heat.json in Fahrenheit, once with whole degrees and
/// once with decimals, so that a value has up to seven characters, drawn
/// at the widest popup: each chip ends 14 px left of its card's right
/// edge, where a value without a chip ends; its text lies 7 px inside it
/// at both sides; it is no wider than the value width that the popup's
/// width counts for its line, whatever face the host draws the semibold
/// text in, so the line's name loses no room to it; and it shares its
/// line name's vertical center.
#[test]
fn c_applet_popup_59__bounds() {
    puron_testkit::limit("C-applet.popup-59", LIMIT, || {
        common::start_in_english();
        let raw = readings("heat.json", "limits");
        let decimals = Settings {
            show_decimals: true,
            ..fahrenheit()
        };
        for settings in [fahrenheit(), decimals] {
            let plan = plan_of(&lay(&raw, &settings, &[]), &[]);
            let mut s = sim(popup::view(&plan), popup::MAX_WIDTH);
            let mut chips = 0;
            for (i, e) in plan.entries.iter().enumerate() {
                let Drawn::Line(l) = e else { continue };
                if !l.chip {
                    continue;
                }
                chips += 1;
                let card = rect(&mut s, popup::card_id(l.card));
                let chip = rect(&mut s, popup::element_id(i, "value"));
                let text = rect(&mut s, popup::element_id(i, "value-text"));
                let name = rect(&mut s, popup::element_id(i, "name"));
                let what = format!(
                    "decimals {}: {} {}",
                    settings.show_decimals, l.text, l.value
                );
                assert!(
                    near(right(&chip), right(&card) - 14.0),
                    "{what}: chip {chip:?} in card {card:?}"
                );
                assert!(
                    near(text.x - chip.x, 7.0) && near(right(&chip) - right(&text), 7.0),
                    "{what}: text {text:?} in chip {chip:?}"
                );
                let room = popup::value_width(l);
                assert!(
                    chip.width <= room + TOL,
                    "{what}: chip {chip:?} wider than its value width {room}"
                );
                assert!(
                    (chip.center().y - name.center().y).abs() <= 1.0,
                    "{what}: chip {chip:?} and name {name:?} off center"
                );
            }
            assert!(
                chips >= 20,
                "decimals {}: only {chips} chips drawn",
                settings.show_decimals
            );
        }
    });
}

/// Checks Back on a page drawn `width` px wide: its button is 32 px high,
/// starts 24 px right of the popup's left edge and ends left of the
/// popup's center, so it is as wide as its content; its icon starts 12 px
/// inside it; icon, text and button share a vertical center; and the
/// separator lies below it.
fn check_back(
    width: f32,
    root: Rectangle,
    button: Rectangle,
    icon: Rectangle,
    text: Rectangle,
    separator: Rectangle,
) {
    assert!(near(button.height, 32.0), "width {width}: Back {button:?}");
    assert!(
        near(button.x - root.x, 24.0),
        "width {width}: Back {button:?} in {root:?}"
    );
    assert!(
        right(&button) < root.center().x,
        "width {width}: Back {button:?} as wide as the page {root:?}"
    );
    assert!(
        near(icon.x - button.x, 12.0),
        "width {width}: icon {icon:?} in Back {button:?}"
    );
    let c = button.center().y;
    assert!(
        (icon.center().y - c).abs() <= 1.0 && (text.center().y - c).abs() <= 1.0,
        "width {width}: icon {icon:?} and text {text:?} off the center of {button:?}"
    );
    assert!(
        separator.y >= bottom(&button),
        "width {width}: separator {separator:?} over Back {button:?}"
    );
}

/// The Settings page and the About page, each drawn at the narrowest and
/// the widest popup: Back is a small rounded button 32 px high at the
/// left of the page's side padding, as wide as its icon and text with
/// 12 px of padding, all on one vertical center, above the separator.
#[test]
fn c_applet_popup_60() {
    puron_testkit::limit("C-applet.popup-60", LIMIT, || {
        let page = settings_plan();
        let about = about_plan();
        for width in WIDTHS {
            let mut s = sim(settings::view(&page), width);
            let root = rect(&mut s, Id::new("root"));
            check_back(
                width,
                root,
                rect(&mut s, settings::id("back")),
                rect(&mut s, settings::id("back-icon")),
                rect(&mut s, settings::id("back-text")),
                rect(&mut s, settings::id("separator")),
            );
            let mut s = sim(about::view(&about), width);
            let root = rect(&mut s, Id::new("root"));
            check_back(
                width,
                root,
                rect(&mut s, popup::element_id(0, "button")),
                rect(&mut s, popup::element_id(0, "icon")),
                rect(&mut s, popup::element_id(0, "text")),
                rect(&mut s, popup::entry_id(1)),
            );
        }
    });
}

/// The looks of the separators of `plan`, in order, with their indexes.
fn separators(plan: &Plan) -> Vec<(usize, SeparatorLook)> {
    plan.entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| match e {
            Drawn::Separator(look) => Some((i, *look)),
            _ => None,
        })
        .collect()
}

/// The captured readings with the pins `P1`: the separators between
/// Temperature and Fan and between Fan and Voltage are space, and the
/// last one, directly above "Settings", is a line; with no readings the
/// one separator, above "Settings", is the line. Drawn at the widest
/// popup, each space is 18 px high with no line in it, and the line is
/// 1 px high and reaches from 24 px right of the popup's left edge to
/// 24 px left of its right edge.
#[test]
fn c_applet_popup_61() {
    puron_testkit::limit("C-applet.popup-61", LIMIT, || {
        common::start_in_english();
        let plan = capture_plan();
        let message = message_plan();
        let looks = |p: &Plan| -> Vec<SeparatorLook> {
            separators(p).into_iter().map(|(_, l)| l).collect()
        };
        assert_eq!(
            looks(&plan),
            [
                SeparatorLook::Space,
                SeparatorLook::Space,
                SeparatorLook::Rule
            ]
        );
        assert_eq!(looks(&message), [SeparatorLook::Rule]);
        for p in [&plan, &message] {
            let (i, _) = *separators(p).last().expect("a separator");
            assert!(
                matches!(p.entries[i + 1], Drawn::SettingsLink { .. }),
                "the line is not directly above Settings"
            );
        }
        let mut s = sim(popup::view(&plan), popup::MAX_WIDTH);
        let root = rect(&mut s, Id::new("root"));
        for (i, look) in separators(&plan) {
            match look {
                SeparatorLook::Space => {
                    let r = rect(&mut s, popup::entry_id(i));
                    assert!(near(r.height, 18.0), "space {i} {r:?}");
                    assert!(
                        !has(&mut s, popup::element_id(i, "rule")),
                        "space {i} holds a line"
                    );
                }
                SeparatorLook::Rule => {
                    let r = rect(&mut s, popup::element_id(i, "rule"));
                    assert!(near(r.height, 1.0), "line {i} {r:?}");
                    assert!(
                        near(r.x - root.x, 24.0) && near(right(&root) - right(&r), 24.0),
                        "line {i} {r:?} in {root:?}"
                    );
                }
            }
        }
    });
}

/// The captured readings with the pins `P1`, and no readings at all, each
/// drawn at the narrowest and the widest popup: "Settings" and "About"
/// are two buttons 36 px high side by side in one row, "Settings" at the
/// left, of equal width (152 px each at the narrowest popup), 8 px apart,
/// from 24 px right of the popup's left edge to 24 px left of its right
/// edge, below the line of the last separator.
#[test]
fn c_applet_popup_62() {
    puron_testkit::limit("C-applet.popup-62", LIMIT, || {
        common::start_in_english();
        for plan in [capture_plan(), message_plan()] {
            let find = |pick: fn(&Drawn) -> bool| {
                plan.entries
                    .iter()
                    .position(pick)
                    .expect("a button of the foot")
            };
            let settings_at = find(|e| matches!(e, Drawn::SettingsLink { .. }));
            let about_at = find(|e| matches!(e, Drawn::HomepageLink { .. }));
            let (rule_at, _) = *separators(&plan).last().expect("a separator");
            for width in WIDTHS {
                let mut s = sim(popup::view(&plan), width);
                let root = rect(&mut s, Id::new("root"));
                let set = rect(&mut s, popup::entry_id(settings_at));
                let about = rect(&mut s, popup::entry_id(about_at));
                let rule = rect(&mut s, popup::entry_id(rule_at));
                let what = format!("width {width}: Settings {set:?}, About {about:?}");
                assert!(
                    near(set.height, 36.0) && near(about.height, 36.0),
                    "{what}: height"
                );
                assert!(near(set.y, about.y), "{what}: tops");
                assert!(near(set.width, about.width), "{what}: widths");
                if width == popup::WIDTH {
                    assert!(near(set.width, 152.0), "{what}: width at 360");
                }
                assert!(near(set.x - root.x, 24.0), "{what}: left edge");
                assert!(
                    near(right(&root) - right(&about), 24.0),
                    "{what}: right edge"
                );
                assert!(near(about.x - right(&set), 8.0), "{what}: gap");
                assert!(bottom(&rule) <= set.y, "{what}: under the line {rule:?}");
            }
        }
    });
}
