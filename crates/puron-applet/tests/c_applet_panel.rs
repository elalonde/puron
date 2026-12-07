//! Tests of the panel button, each with a time limit of 5 s. Some check
//! the panel plan alone; others lay out the widgets built from the plan
//! in iced's headless test simulator and measure them. Unless a test says
//! otherwise, the panel is of type Panel, at size M, and the text size is
//! the default, `TextSize::MatchPanel`.
//! Unless a test says otherwise, the items come from
//! `puron_core::panel::panel` with the captured readings and the pinned
//! list `P1` of `pins.json`. The icon theme test runs in a fresh run of
//! this test binary whose `XDG_DATA_DIRS` holds the project's icon files
//! in a temporary hicolor tree.
#![allow(non_snake_case)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use cosmic::applet::cosmic_panel_config::PanelSize;
use cosmic::applet::{Context, PanelType, Size as AppletSize};
use cosmic::iced::theme::Base;
use cosmic::iced::{Length, Rectangle, Size};
use cosmic::widget::{container, Id};
use cosmic::Theme;
use iced_test::{selector, Simulator};
use puron_applet::panel::{self, Element, Orientation, Place, Plan};
use puron_applet::popup::{self, Drawn};
use puron_config::Config;
use puron_core::menu::{self, Report};
use puron_core::panel::{Panel, State};
use puron_core::rows::{Class, Kind, RawReading};
use puron_core::settings::{Settings, TemperatureUnit, TextSize};
use puron_testkit::cfg;

const LIMIT: u64 = 5;
const CHILD: &str = "PURON_PANEL_CHILD";
/// The button's size across the panel in px: the height of a horizontal
/// button, the width of a vertical one.
const BUTTON: f32 = 48.0;
/// The simulator window's size along the panel in px.
const LONG: f32 = 600.0;
/// The scale factor at which a snapshot is rendered.
const SCALE: f32 = 2.0;

const FAN: &str = "puron-fan-symbolic";
const TEMP: &str = "puron-temperature-symbolic";
const GPU: &str = "puron-gpu-temperature-symbolic";
const DRIVE: &str = "drive-harddisk-system-symbolic";
const VOLT: &str = "puron-voltage-symbolic";
const CPU: &str = "puron-cpu-temperature-symbolic";
const MEMORY: &str = "puron-memory-temperature-symbolic";
const WIFI: &str = "network-wireless-symbolic";
const WIRED: &str = "network-wired-symbolic";
/// The empty-state icon: the symbolic form of Puron's app icon.
const EMPTY: &str = "io.github.elalonde.Puron-symbolic";

fn raw(name: &str) -> String {
    std::fs::read_to_string(puron_testkit::fixture("raw", name)).expect("read fixture")
}

fn capture() -> Vec<RawReading> {
    serde_json::from_str(&raw("capture.json")).expect("parse capture.json")
}

fn pinned(name: &str) -> Vec<String> {
    serde_json::from_str::<BTreeMap<String, Vec<String>>>(&raw("pins.json"))
        .expect("parse pins.json")
        .remove(name)
        .expect("X-raw-pins set")
}

/// The settings of most tests: icons on or off, and kind labels off, so
/// that the panel is the one from before kind labels existed.
fn settings(icons: bool) -> Settings {
    Settings {
        show_panel_icons: icons,
        show_panel_labels: false,
        ..Settings::default()
    }
}

fn core_panel(raw: &[RawReading], pins: &[String], icons: bool) -> Panel {
    let s = settings(icons);
    puron_core::panel::panel(&menu::shown(raw, &s), pins, &s, &State::default())
}

/// The icon size in px that libcosmic gives for panel size M.
fn m_icon_size() -> f32 {
    PanelSize::M.get_applet_icon_size(true) as f32
}

/// Where the button is drawn in most tests: panel size M, on a panel of
/// type Panel, in orientation `o`.
fn m_place(o: Orientation) -> Place {
    place(PanelSize::M, PanelType::Panel, o)
}

/// The place that libcosmic's context gives for a panel of `size` and
/// `panel_type`, in orientation `o`. Size and type are set here, so the
/// environment cannot change them.
fn place(size: PanelSize, panel_type: PanelType, o: Orientation) -> Place {
    Place {
        orientation: o,
        ..Place::of(&Context {
            size: AppletSize::PanelSize(size),
            panel_type,
            ..Context::default()
        })
    }
}

/// The panel button with the popup closed and no message for the hover
/// texts' surfaces: these tests measure the layout only.
fn plain_button<'a>(plan: &Plan, place: &Place) -> cosmic::Element<'a, ()> {
    let context = Context::default();
    let hovering = panel::Hovering {
        context: &context,
        popup_open: false,
        on_surface: |_| (),
    };
    panel::button(plan, place, (), &hovering)
}

fn plan_of(p: &Panel, o: Orientation) -> Plan {
    panel::plan(p, &m_place(o), &Settings::default())
}

fn p1_plan(icons: bool, o: Orientation) -> Plan {
    plan_of(&core_panel(&capture(), &pinned("P1"), icons), o)
}

/// The plan's elements, one string each: the item index, then
/// `icon <name>`, `slot` or `text <text>`.
fn kinds(plan: &Plan) -> Vec<String> {
    plan.elements
        .iter()
        .map(|e| match e {
            Element::Icon { item, name } => format!("{item} icon {name}"),
            Element::Slot { item } => format!("{item} slot"),
            Element::Label { item, text } => format!("{item} label {text}"),
            Element::Text { item, text } => format!("{item} text {text}"),
        })
        .collect()
}

fn names(plan: &Plan) -> Vec<&'static str> {
    plan.elements
        .iter()
        .filter_map(|e| match e {
            Element::Icon { name, .. } => Some(*name),
            _ => None,
        })
        .collect()
}

type Sim = Simulator<'static, (), Theme, cosmic::Renderer>;

/// A simulator holding the button: the plan's content in a container
/// with the ID `root`, `BUTTON` px across the panel, in a window `LONG` px
/// along it.
fn simulate(plan: &Plan) -> Sim {
    simulate_along(plan, LONG)
}

/// As `simulate`, in a window `long` px along the panel, for a plan with
/// more items than `LONG` px holds.
fn simulate_along(plan: &Plan, long: f32) -> Sim {
    let content = container(panel::view::<()>(plan)).id(Id::new("root"));
    let (button, window) = match plan.orientation {
        Orientation::Horizontal => (
            content.height(Length::Fixed(BUTTON)),
            Size::new(long, BUTTON),
        ),
        Orientation::Vertical => (
            content.width(Length::Fixed(BUTTON)),
            Size::new(BUTTON, long),
        ),
    };
    Simulator::with_size(Default::default(), window, button)
}

fn bounds(sim: &mut Sim, id: Id) -> Rectangle {
    sim.find(selector::id(id.clone()))
        .unwrap_or_else(|e| panic!("find {id:?}: {e:?}"))
        .bounds()
}

/// The laid-out rectangles of the plan's elements, in plan order.
fn rects(sim: &mut Sim, plan: &Plan) -> Vec<Rectangle> {
    (0..plan.elements.len())
        .map(|i| bounds(sim, panel::element_id(i)))
        .collect()
}

fn near(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

fn is_text(e: &Element) -> bool {
    matches!(e, Element::Text { .. })
}

/// A rendered snapshot's pixels, as RGBA rows at `SCALE`; `at` drops the
/// alpha.
struct Pixels {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl Pixels {
    fn at(&self, x: u32, y: u32) -> [u8; 3] {
        let i = ((y * self.width + x) * 4) as usize;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2]]
    }

    /// The pixels inside a layout rectangle, whose edges are scaled and
    /// rounded inward.
    fn inside(&self, r: &Rectangle) -> Vec<[u8; 3]> {
        let x0 = (r.x * SCALE).ceil() as u32;
        let y0 = (r.y * SCALE).ceil() as u32;
        let x1 = (((r.x + r.width) * SCALE).floor() as u32).min(self.width);
        let y1 = (((r.y + r.height) * SCALE).floor() as u32).min(self.height);
        let mut v = Vec::new();
        for y in y0..y1 {
            for x in x0..x1 {
                v.push(self.at(x, y));
            }
        }
        v
    }
}

fn rgb8(c: cosmic::iced::Color) -> [u8; 3] {
    let q = |v: f32| (v * 255.0).round() as u8;
    [q(c.r), q(c.g), q(c.b)]
}

/// Renders the button with `Theme::dark()` and returns its pixels with the
/// theme's background and text colours. It fails unless the pixel at
/// (0, 0) has the background colour.
fn snapshot(sim: &mut Sim, test: &str) -> (Pixels, [u8; 3], [u8; 3]) {
    let theme = Theme::dark();
    let snap = sim.snapshot(&theme).expect("snapshot");
    let dir = scratch(test);
    let stem = dir.join("snap.png");
    assert!(snap.matches_image(&stem).expect("write snapshot"));
    let file = std::fs::File::open(dir.join("snap-tiny-skia.png")).expect("snapshot png");
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .expect("png header");
    let mut rgba = vec![0; reader.output_buffer_size().expect("png size")];
    let info = reader.next_frame(&mut rgba).expect("png frame");
    assert_eq!(info.color_type, png::ColorType::Rgba);
    // A run with PURON_KEEP_SNAPSHOTS set keeps the snapshot, so that a
    // person can look at what the test saw.
    if std::env::var_os("PURON_KEEP_SNAPSHOTS").is_none() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    let px = Pixels {
        width: info.width,
        height: info.height,
        rgba,
    };
    let base = theme.base();
    let (bg, fg) = (rgb8(base.background_color), rgb8(base.text_color));
    assert_eq!(px.at(0, 0), bg, "background pixel");
    (px, bg, fg)
}

fn scratch(test: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("puron-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("scratch dir");
    d
}

#[test]
fn c_applet_panel_1() {
    puron_testkit::limit("C-applet.panel-1", LIMIT, || {
        let core = core_panel(&capture(), &pinned("P1"), true);
        let plan = plan_of(&core, Orientation::Horizontal);
        let texts: Vec<String> = core
            .items
            .iter()
            .map(|i| match i {
                puron_core::panel::Item::Pin { value, .. } => {
                    puron_applet::i18n::panel_value(value.as_ref().map(|v| v.as_ref()))
                }
                puron_core::panel::Item::EmptyState => panic!("pin item"),
            })
            .collect();
        let want: Vec<String> = [CPU, DRIVE, WIFI, FAN]
            .iter()
            .zip(&texts)
            .enumerate()
            .flat_map(|(i, (n, t))| [format!("{i} icon {n}"), format!("{i} text {t}")])
            .collect();
        assert_eq!(kinds(&plan), want);
        let mut sim = simulate(&plan);
        let r = rects(&mut sim, &plan);
        for i in 1..r.len() {
            assert!(
                r[i].x >= r[i - 1].x + r[i - 1].width,
                "element {i} left {} before {} right {}",
                r[i].x,
                i - 1,
                r[i - 1].x + r[i - 1].width
            );
        }
    });
}

#[test]
fn c_applet_panel_2() {
    puron_testkit::limit("C-applet.panel-2", LIMIT, || {
        let plan = p1_plan(true, Orientation::Horizontal);
        let mut sim = simulate(&plan);
        let r = rects(&mut sim, &plan);
        let mut n = 0;
        for i in 1..r.len() {
            if is_text(&plan.elements[i - 1]) && !is_text(&plan.elements[i]) {
                let gap = r[i].x - (r[i - 1].x + r[i - 1].width);
                assert!(near(gap, 9.0, 0.5), "text {} to icon {i}: {gap}", i - 1);
                n += 1;
            }
        }
        assert_eq!(n, 3, "three text-to-icon gaps in P1");
    });
}

#[test]
fn c_applet_panel_3() {
    puron_testkit::limit("C-applet.panel-3", LIMIT, || {
        let on = p1_plan(true, Orientation::Horizontal);
        assert_eq!(on.padding, 0);
        assert_eq!(on.icon_padding, 9.0);
        let mut sim = simulate(&on);
        let r = rects(&mut sim, &on);
        for i in (0..r.len()).step_by(2) {
            let gap = r[i + 1].x - (r[i].x + r[i].width);
            assert!(near(gap, 9.0, 0.5), "icon {i} to its text: {gap}");
        }
        let off = p1_plan(false, Orientation::Horizontal);
        assert_eq!(off.padding, 4);
        assert!(off.elements.iter().all(is_text));
        let mut sim = simulate(&off);
        let root = bounds(&mut sim, Id::new("root"));
        let r = rects(&mut sim, &off);
        let first = r[0].x - root.x;
        assert!(
            near(first, 4.0, 0.5),
            "first text from the content's left: {first}"
        );
        for i in 1..r.len() {
            let gap = r[i].x - (r[i - 1].x + r[i - 1].width);
            assert!(near(gap, 8.0, 0.5), "texts {} and {i}: {gap}", i - 1);
        }
    });
}

#[test]
fn c_applet_panel_4() {
    puron_testkit::limit("C-applet.panel-4", LIMIT, || {
        let plan = p1_plan(true, Orientation::Horizontal);
        let mut sim = simulate(&plan);
        let root = bounds(&mut sim, Id::new("root"));
        assert_eq!(root.height, BUTTON);
        let centre = root.y + root.height / 2.0;
        let r = rects(&mut sim, &plan);
        let mut n = 0;
        for (i, e) in plan.elements.iter().enumerate() {
            if is_text(e) {
                let c = r[i].y + r[i].height / 2.0;
                assert!(near(c, centre, 1.0), "text {i} centre {c}, button {centre}");
                n += 1;
            }
        }
        assert_eq!(n, 4, "four texts in P1");
    });
}

#[test]
fn c_applet_panel_5() {
    puron_testkit::limit("C-applet.panel-5", LIMIT, || {
        let h = p1_plan(true, Orientation::Horizontal);
        let v = p1_plan(true, Orientation::Vertical);
        assert_eq!(v.orientation, Orientation::Vertical);
        assert_eq!(kinds(&v), kinds(&h));
        assert_eq!(v.elements.len(), 8);
        let mut sim = simulate(&v);
        let r = rects(&mut sim, &v);
        for i in 1..r.len() {
            assert!(
                r[i].y >= r[i - 1].y + r[i - 1].height,
                "element {i} top {} above {} bottom {}",
                r[i].y,
                i - 1,
                r[i - 1].y + r[i - 1].height
            );
        }
    });
}

#[test]
fn c_applet_panel_6() {
    puron_testkit::limit("C-applet.panel-6", LIMIT, || {
        let plan = p1_plan(true, Orientation::Vertical);
        let mut sim = simulate(&plan);
        let root = bounds(&mut sim, Id::new("root"));
        assert_eq!(root.width, BUTTON);
        let centre = root.x + root.width / 2.0;
        let r = rects(&mut sim, &plan);
        assert_eq!(r.len(), 8, "eight elements in P1");
        for (i, r) in r.iter().enumerate() {
            let c = r.x + r.width / 2.0;
            assert!(
                near(c, centre, 1.0),
                "element {i} centre {c}, button {centre}"
            );
        }
    });
}

#[test]
fn c_applet_panel_7() {
    puron_testkit::limit("C-applet.panel-7", LIMIT, || {
        let plan = plan_of(
            &core_panel(&[], &pinned("P5"), true),
            Orientation::Horizontal,
        );
        assert_eq!(kinds(&plan), ["0 slot", "0 text ⚠", "1 slot", "1 text ⚠"]);
        assert_eq!(puron_applet::i18n::text("missing-value"), "⚠");
        let mut sim = simulate(&plan);
        let r = rects(&mut sim, &plan);
        let size = m_icon_size();
        let (px, bg, _) = snapshot(&mut sim, "c_applet_panel_7");
        for i in [0, 2] {
            assert!(near(r[i].width, size, 0.5), "slot {i} width {}", r[i].width);
            assert!(
                near(r[i].height, size, 0.5),
                "slot {i} height {}",
                r[i].height
            );
            let p = px.inside(&r[i]);
            assert!(!p.is_empty());
            let other = p.iter().filter(|c| **c != bg).count();
            assert_eq!(other, 0, "slot {i}: pixels that are not background");
        }
    });
}

#[test]
fn c_applet_panel_8() {
    puron_testkit::limit("C-applet.panel-8", LIMIT, || {
        let plan = p1_plan(true, Orientation::Horizontal);
        let mut sim = simulate(&plan);
        let r = rects(&mut sim, &plan);
        let size = m_icon_size();
        let mut n = 0;
        for (i, e) in plan.elements.iter().enumerate() {
            if let Element::Icon { .. } = e {
                assert!(near(r[i].width, size, 0.5), "icon {i} width {}", r[i].width);
                assert!(
                    near(r[i].height, size, 0.5),
                    "icon {i} height {}",
                    r[i].height
                );
                n += 1;
            }
        }
        assert_eq!(n, 4);
    });
}

#[test]
fn c_applet_panel_9() {
    puron_testkit::limit("C-applet.panel-9", LIMIT, || {
        let k: serde_json::Value = serde_json::from_str(&raw("kinds.json")).expect("kinds.json");
        let readings: Vec<RawReading> = serde_json::from_value(k["R"].clone()).expect("R");
        let pins: Vec<String> = serde_json::from_value(k["P"].clone()).expect("P");
        let plan = plan_of(&core_panel(&readings, &pins, true), Orientation::Horizontal);
        assert_eq!(names(&plan), [GPU, DRIVE, TEMP, FAN, VOLT, VOLT]);
    });
}

/// Copies the project's six icon files into a hicolor tree under `share`
/// and writes a minimal `index.theme` for it, since the system may have
/// none for hicolor.
fn icon_tree(share: &Path) {
    let status = share.join("icons/hicolor/scalable/status");
    std::fs::create_dir_all(&status).expect("icon dir");
    let src =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/icons/hicolor/scalable/status");
    let mut n = 0;
    for f in std::fs::read_dir(&src).expect("data/icons") {
        let f = f.expect("entry").path();
        if f.extension().is_some_and(|x| x == "svg") {
            std::fs::copy(&f, status.join(f.file_name().unwrap())).expect("copy icon");
            n += 1;
        }
    }
    assert_eq!(n, 6, "Puron's six icon files");
    std::fs::write(
        share.join("icons/hicolor/index.theme"),
        "[Icon Theme]\nName=hicolor\nComment=Puron test\nDirectories=scalable/status\n\n\
         [scalable/status]\nSize=16\nMinSize=8\nMaxSize=512\nType=Scalable\nContext=Status\n",
    )
    .expect("index.theme");
}

/// Runs test `test` again in a child process whose `XDG_DATA_DIRS` puts a
/// hicolor tree of the project's icon files before the system's, so that
/// the icons are found by name as after an install. Returns true in the
/// parent, once the child has passed, and false in the child, which then
/// runs the body of the test.
fn in_icon_child(test: &str) -> bool {
    if std::env::var_os(CHILD).is_some() {
        return false;
    }
    let dir = scratch(&format!("{test}-share"));
    icon_tree(&dir);
    let out = puron_testkit::rerun_self(test)
        .env("XDG_DATA_DIRS", format!("{}:/usr/share", dir.display()))
        .env(CHILD, "1")
        .output()
        .expect("run child");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "child: {}\n{}{}",
        out.status,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    true
}

/// Checks that icon `name`, drawn in rectangle `r` of snapshot `px`, is
/// symbolic: every pixel that is not the background `bg` is the
/// foreground `fg` or a blend of the two, and at least one pixel is the
/// foreground. A full-color icon fails the first check, and an icon that
/// the themes do not have, which leaves its square empty, the second.
fn assert_symbolic(px: &Pixels, r: &Rectangle, bg: [u8; 3], fg: [u8; 3], name: &str) {
    let within = |a: u8, b: f32| (f32::from(a) - b).abs() <= 2.0;
    let mut at_fg = 0;
    for p in px.inside(r) {
        if p == bg {
            continue;
        }
        // How far the pixel lies from the background towards the
        // foreground, as t in [0, 1]: its projection onto the line
        // between the two colours. The pixel must then be within 2
        // of that blend in each channel.
        let d: Vec<f32> = (0..3)
            .map(|c| f32::from(fg[c]) - f32::from(bg[c]))
            .collect();
        let q: Vec<f32> = (0..3).map(|c| f32::from(p[c]) - f32::from(bg[c])).collect();
        let dd: f32 = d.iter().map(|x| x * x).sum();
        let t = ((0..3).map(|c| d[c] * q[c]).sum::<f32>() / dd).clamp(0.0, 1.0);
        let ok = (0..3).all(|c| within(p[c], f32::from(bg[c]) + t * d[c]));
        assert!(
            ok,
            "icon {name}: pixel {p:?} off the segment {bg:?}..{fg:?}"
        );
        if (0..3).all(|c| within(p[c], f32::from(fg[c]))) {
            at_fg += 1;
        }
    }
    assert!(at_fg > 0, "icon {name}: no pixel at the foreground {fg:?}");
}

#[test]
fn c_applet_panel_11() {
    puron_testkit::limit("C-applet.panel-11", LIMIT, || {
        if in_icon_child("c_applet_panel_11") {
            return;
        }
        let plan = p1_plan(true, Orientation::Horizontal);
        let mut sim = simulate(&plan);
        let r = rects(&mut sim, &plan);
        let (px, bg, fg) = snapshot(&mut sim, "c_applet_panel_11");
        let mut n = 0;
        for (i, e) in plan.elements.iter().enumerate() {
            let Element::Icon { name, .. } = e else {
                continue;
            };
            assert_symbolic(&px, &r[i], bg, fg, &format!("{i} {name}"));
            n += 1;
        }
        assert_eq!(n, 4);
    });
}

#[test]
fn c_applet_panel_12() {
    puron_testkit::limit("C-applet.panel-12", LIMIT, || {
        let p2 = pinned("P2");
        assert!(p2.is_empty());
        for icons in [true, false] {
            let plan = plan_of(&core_panel(&capture(), &p2, icons), Orientation::Horizontal);
            assert_eq!(kinds(&plan), [format!("0 icon {EMPTY}")], "icons {icons}");
        }
    });
}

#[test]
fn c_applet_panel_13() {
    puron_testkit::limit("C-applet.panel-13", LIMIT, || {
        let plan = p1_plan(false, Orientation::Horizontal);
        assert_eq!(plan.elements.len(), 4);
        assert!(plan.elements.iter().all(is_text), "{:?}", kinds(&plan));
    });
}

#[test]
fn c_applet_panel_16() {
    puron_testkit::limit("C-applet.panel-16", LIMIT, || {
        let plan = p1_plan(true, Orientation::Vertical);
        let mut sim = simulate(&plan);
        let r = rects(&mut sim, &plan);
        let (mut own, mut next) = (0, 0);
        for i in 1..r.len() {
            let gap = r[i].y - (r[i - 1].y + r[i - 1].height);
            match (is_text(&plan.elements[i - 1]), is_text(&plan.elements[i])) {
                (false, true) => {
                    assert!(near(gap, 5.0, 0.5), "icon {} to its text: {gap}", i - 1);
                    own += 1;
                }
                (true, false) => {
                    assert!(near(gap, 5.0, 0.5), "text {} to icon {i}: {gap}", i - 1);
                    next += 1;
                }
                _ => panic!("elements {} and {i}: not icon and text", i - 1),
            }
        }
        assert_eq!(
            (own, next),
            (4, 3),
            "P1's icon-to-text and text-to-icon gaps"
        );
    });
}

/// The eight text sizes in the order the settings list them, written out
/// here so that a reordered list in the code fails.
const SIZES: [TextSize; 8] = [
    TextSize::MatchPanel,
    TextSize::Px10,
    TextSize::Px12,
    TextSize::Px14,
    TextSize::Px16,
    TextSize::Px18,
    TextSize::Px20,
    TextSize::Px24,
];

/// COSMIC's five panel sizes, smallest first.
const PANEL_SIZES: [PanelSize; 5] = [
    PanelSize::XS,
    PanelSize::S,
    PanelSize::M,
    PanelSize::L,
    PanelSize::XL,
];

/// The default settings with icons on and the two text sizes `panel` and
/// `dock`.
fn sized(panel: TextSize, dock: TextSize) -> Settings {
    Settings {
        panel_text_size: panel,
        dock_text_size: dock,
        ..settings(true)
    }
}

/// The plan of the items of P1 with icons on, at `place`, with `s`.
fn p1_at(place: &Place, s: &Settings) -> Plan {
    panel::plan(&core_panel(&capture(), &pinned("P1"), true), place, s)
}

/// A horizontal place on a panel of type Panel at `size`.
fn h_panel(size: PanelSize) -> Place {
    place(size, PanelType::Panel, Orientation::Horizontal)
}

/// A simulator holding the button's content alone, without the button,
/// in a viewport 2000 × 200 px, so that nothing around the content limits
/// the size of its texts.
fn content_alone(plan: &Plan) -> Sim {
    let content = container(panel::view::<()>(plan)).id(Id::new("root"));
    Simulator::with_size(Default::default(), Size::new(2000.0, 200.0), content)
}

/// A simulator holding the panel button itself, as the applet draws it at
/// `place`, in a viewport 2000 × 200 px. Its rectangle has the ID
/// `button`.
fn in_button(plan: &Plan, place: &Place) -> Sim {
    let b = container(plain_button(plan, place)).id(Id::new("button"));
    Simulator::with_size(Default::default(), Size::new(2000.0, 200.0), b)
}

/// The rectangles of the plan's text elements, in plan order.
fn text_rects(sim: &mut Sim, plan: &Plan) -> Vec<Rectangle> {
    let r = rects(sim, plan);
    plan.elements
        .iter()
        .zip(r)
        .filter(|(e, _)| is_text(e))
        .map(|(_, r)| r)
        .collect()
}

/// The height of the `CPU` pin's value text, the first text of P1, which
/// the popup's order puts first.
fn cpu_height(sim: &mut Sim, plan: &Plan) -> f32 {
    text_rects(sim, plan)[0].height
}

fn mid_y(r: &Rectangle) -> f32 {
    r.y + r.height / 2.0
}

fn mid_x(r: &Rectangle) -> f32 {
    r.x + r.width / 2.0
}

/// On a panel of type Panel at size S (icon 20 px), with the dock's size
/// fixed at 10 px, each of the eight panel text sizes in turn gives the
/// plan a text size of 17 (`TextSize::MatchPanel`), 10, 12, 14, 16, 18, 20 and
/// 24 px. Then, with no readings and the pins of P5 at size M, both "⚠"
/// texts are higher at 20 px than at 10 px.
#[test]
fn c_applet_panel_17() {
    puron_testkit::limit("C-applet.panel-17", LIMIT, || {
        let s_place = h_panel(PanelSize::S);
        assert_eq!(s_place.icon_size, 20, "icon size at S");
        let got: Vec<u16> = SIZES
            .iter()
            .map(|&t| p1_at(&s_place, &sized(t, TextSize::Px10)).text_size)
            .collect();
        assert_eq!(got, [17, 10, 12, 14, 16, 18, 20, 24], "text sizes");

        let p5 = core_panel(&[], &pinned("P5"), true);
        let heights = |t: TextSize| -> Vec<f32> {
            let plan = panel::plan(&p5, &m_place(Orientation::Horizontal), &sized(t, t));
            assert_eq!(kinds(&plan), ["0 slot", "0 text ⚠", "1 slot", "1 text ⚠"]);
            let mut sim = simulate(&plan);
            text_rects(&mut sim, &plan)
                .iter()
                .map(|r| r.height)
                .collect()
        };
        let (big, small) = (heights(TextSize::Px20), heights(TextSize::Px10));
        assert_eq!(big.len(), 2, "two ⚠ texts");
        for i in 0..2 {
            assert!(
                big[i] > small[i],
                "⚠ {i}: {} at 20 px, {} at 10 px",
                big[i],
                small[i]
            );
        }
    });
}

/// At size S (icon 20 px) on a dock, with the panel's size fixed at
/// 24 px, each of the eight dock text sizes gives 17, 10, 12, 14, 16, 18,
/// 20 and 24 px. On a panel of another type, named "Panel 2", with 20 px
/// for panels and 10 px for docks, the panel's setting applies: 20 px.
#[test]
fn c_applet_panel_18() {
    puron_testkit::limit("C-applet.panel-18", LIMIT, || {
        let dock = place(PanelSize::S, PanelType::Dock, Orientation::Horizontal);
        let got: Vec<u16> = SIZES
            .iter()
            .map(|&t| p1_at(&dock, &sized(TextSize::Px24, t)).text_size)
            .collect();
        assert_eq!(got, [17, 10, 12, 14, 16, 18, 20, 24], "on a dock");
        let other = place(
            PanelSize::S,
            PanelType::Other("Panel 2".to_string()),
            Orientation::Horizontal,
        );
        let plan = p1_at(&other, &sized(TextSize::Px20, TextSize::Px10));
        assert_eq!(plan.text_size, 20, "on a panel of another type");
    });
}

/// With `TextSize::MatchPanel` on a panel, the icon size that libcosmic gives
/// for the sizes XS, S, M, L and XL and for the custom sizes 16, 40 and
/// 100 is 16, 20, 28, 32, 48, 8, 20 and 50 px, and the text size is seven
/// eighths of it rounded down, at least 8: 14, 17, 24, 28, 42, 8, 17 and
/// 43 px.
#[test]
fn c_applet_panel_19() {
    puron_testkit::limit("C-applet.panel-19", LIMIT, || {
        let sizes = PANEL_SIZES.into_iter().chain([
            PanelSize::Custom(16),
            PanelSize::Custom(40),
            PanelSize::Custom(100),
        ]);
        let s = sized(TextSize::MatchPanel, TextSize::Px10);
        let (icons, texts): (Vec<u16>, Vec<u16>) = sizes
            .map(|size| {
                let plan = p1_at(&h_panel(size), &s);
                (plan.icon_size, plan.text_size)
            })
            .unzip();
        assert_eq!(icons, [16, 20, 28, 32, 48, 8, 20, 50], "icon sizes");
        assert_eq!(texts, [14, 17, 24, 28, 42, 8, 17, 43], "text sizes");
    });
}

/// With `TextSize::MatchPanel`, icons on, on a horizontal panel at each size XS
/// to XL: the panel is 32, 40, 56, 64 and 80 px thick; laid out alone,
/// each text of the content is no higher than that, and the `CPU` text
/// grows strictly from size to size; in the button, each text's vertical
/// centre is within 1 px of the button's.
#[test]
fn c_applet_panel_20() {
    puron_testkit::limit("C-applet.panel-20", LIMIT, || {
        let s = sized(TextSize::MatchPanel, TextSize::Px10);
        let mut last = 0.0;
        for (size, thick) in PANEL_SIZES.into_iter().zip([32.0, 40.0, 56.0, 64.0, 80.0]) {
            let place = h_panel(size.clone());
            assert_eq!(f32::from(place.thickness()), thick, "thickness at {size:?}");
            let plan = p1_at(&place, &s);
            let mut sim = content_alone(&plan);
            let texts = text_rects(&mut sim, &plan);
            assert_eq!(texts.len(), 4, "four texts in P1");
            for (i, r) in texts.iter().enumerate() {
                assert!(r.height <= thick, "{size:?} text {i} height {}", r.height);
            }
            let cpu = texts[0].height;
            assert!(cpu > last, "{size:?}: CPU text {cpu}, before {last}");
            last = cpu;

            let mut sim = in_button(&plan, &place);
            let button = bounds(&mut sim, Id::new("button"));
            for (i, r) in text_rects(&mut sim, &plan).iter().enumerate() {
                assert!(
                    near(mid_y(r), mid_y(&button), 1.0),
                    "{size:?} text {i} centre {}, button {}",
                    mid_y(r),
                    mid_y(&button)
                );
            }
        }
    });
}

/// A fixed 24 px text is not fitted to the panel. On the custom size 16
/// (icon 8 px, 16 px thick) and at XL the plan keeps 24 px, and the
/// button at custom 16 stays 16 px high. In the button, the `CPU` text at
/// 24 px is as high at L as at XL, where it fits, and at each of them
/// higher than at 20 px. Laid out alone, the content's `CPU` text at
/// 24 px is as high at custom 16 as at XL.
#[test]
fn c_applet_panel_21() {
    puron_testkit::limit("C-applet.panel-21", LIMIT, || {
        let px24 = sized(TextSize::Px24, TextSize::Px10);
        let px20 = sized(TextSize::Px20, TextSize::Px10);
        let tiny = h_panel(PanelSize::Custom(16));
        assert_eq!((tiny.icon_size, tiny.thickness()), (8, 16), "custom 16");
        let (l, xl) = (h_panel(PanelSize::L), h_panel(PanelSize::XL));
        assert_eq!(p1_at(&tiny, &px24).text_size, 24, "plan at custom 16");
        assert_eq!(p1_at(&xl, &px24).text_size, 24, "plan at XL");

        let in_btn = |place: &Place, s: &Settings| -> f32 {
            let plan = p1_at(place, s);
            cpu_height(&mut in_button(&plan, place), &plan)
        };
        let (l24, xl24) = (in_btn(&l, &px24), in_btn(&xl, &px24));
        assert!(near(l24, xl24, 0.5), "24 px: {l24} at L, {xl24} at XL");
        assert!(l24 > in_btn(&l, &px20), "L: 24 px against 20 px");
        assert!(xl24 > in_btn(&xl, &px20), "XL: 24 px against 20 px");

        let plan = p1_at(&tiny, &px24);
        let mut sim = in_button(&plan, &tiny);
        let h = bounds(&mut sim, Id::new("button")).height;
        assert!(near(h, 16.0, 0.5), "button height {h} at custom 16");

        let alone = |place: &Place| -> f32 {
            let plan = p1_at(place, &px24);
            cpu_height(&mut content_alone(&plan), &plan)
        };
        let (a16, axl) = (alone(&tiny), alone(&xl));
        assert!(
            near(a16, axl, 0.5),
            "alone: {a16} at custom 16, {axl} at XL"
        );
    });
}

/// At size M with icons on, the text sizes 14, 24 and 10 px change the
/// plan only in its text size; in each, every icon is the icon size wide
/// and high, and 9 px separate each icon from its text and each text from
/// the next icon.
#[test]
fn c_applet_panel_22() {
    puron_testkit::limit("C-applet.panel-22", LIMIT, || {
        let place = m_place(Orientation::Horizontal);
        let plans: Vec<Plan> = [TextSize::Px14, TextSize::Px24, TextSize::Px10]
            .iter()
            .map(|&t| p1_at(&place, &sized(t, TextSize::Px20)))
            .collect();
        assert_eq!(
            plans.iter().map(|p| p.text_size).collect::<Vec<_>>(),
            [14, 24, 10]
        );
        for p in &plans[1..] {
            let same = Plan {
                text_size: plans[0].text_size,
                ..p.clone()
            };
            assert_eq!(same, plans[0], "plans differ in more than the text size");
        }
        let size = m_icon_size();
        for plan in &plans {
            let t = plan.text_size;
            let mut sim = simulate(plan);
            let r = rects(&mut sim, plan);
            for (i, e) in plan.elements.iter().enumerate() {
                if is_text(e) {
                    continue;
                }
                assert!(near(r[i].width, size, 0.5), "{t} px: icon {i} width");
                assert!(near(r[i].height, size, 0.5), "{t} px: icon {i} height");
                let gap = r[i + 1].x - (r[i].x + r[i].width);
                assert!(near(gap, 9.0, 0.5), "{t} px: icon {i} to text {gap}");
                if i > 0 {
                    let gap = r[i].x - (r[i - 1].x + r[i - 1].width);
                    assert!(near(gap, 9.0, 0.5), "{t} px: text to icon {i} {gap}");
                }
            }
        }
    });
}

/// Settings loaded from a store written by the previous version (every
/// other key of the `good` fixture, no text size entry), from an empty
/// store, and from a store whose text size entries hold `Default` and
/// `24`, all give `TextSize::MatchPanel`: on a panel and on a dock, 14 px at XS,
/// 24 px at M and 42 px at XL, in all 18 plans.
#[test]
fn c_applet_panel_23() {
    puron_testkit::limit("C-applet.panel-23", LIMIT, || {
        let update = cfg::build("good");
        for key in ["panel_text_size", "dock_text_size"] {
            std::fs::remove_file(update.id_dir().join(key)).expect("remove entry");
        }
        let empty = cfg::build("empty-none");
        let unusable = cfg::build("empty-none");
        cfg::write(&unusable.id_dir().join("panel_text_size"), b"Default");
        cfg::write(&unusable.id_dir().join("dock_text_size"), b"24");
        let mut n = 0;
        for (name, fx) in [
            ("update", &update),
            ("empty", &empty),
            ("unusable", &unusable),
        ] {
            let s = Config::new(&fx.root).load().settings;
            for panel_type in [PanelType::Panel, PanelType::Dock] {
                for (size, want) in [(PanelSize::XS, 14), (PanelSize::M, 24), (PanelSize::XL, 42)] {
                    let at = place(size.clone(), panel_type.clone(), Orientation::Horizontal);
                    let got = panel::plan(&core_panel(&capture(), &pinned("P1"), true), &at, &s);
                    assert_eq!(got.text_size, want, "{name}, {panel_type:?}, {size:?}");
                    n += 1;
                }
            }
        }
        assert_eq!(n, 18, "plans");
    });
}

/// On a vertical panel at size M with icons on, 24 px and then 10 px give
/// plans down the panel with those text sizes. In each, every element
/// starts below the end of the one before and is centred across the
/// button within 1 px, and the `CPU` text is higher at 24 px than at
/// 10 px.
#[test]
fn c_applet_panel_24() {
    puron_testkit::limit("C-applet.panel-24", LIMIT, || {
        let place = m_place(Orientation::Vertical);
        let mut heights = Vec::new();
        for (t, want) in [(TextSize::Px24, 24), (TextSize::Px10, 10)] {
            let plan = p1_at(&place, &sized(t, TextSize::Px20));
            assert_eq!(plan.orientation, Orientation::Vertical);
            assert_eq!(plan.text_size, want);
            let mut sim = simulate(&plan);
            let root = bounds(&mut sim, Id::new("root"));
            let r = rects(&mut sim, &plan);
            for i in 0..r.len() {
                if i > 0 {
                    let above = r[i - 1].y + r[i - 1].height;
                    assert!(r[i].y >= above, "{want} px: element {i} top above {above}");
                }
                assert!(
                    near(mid_x(&r[i]), mid_x(&root), 1.0),
                    "{want} px: element {i} centre {}, button {}",
                    mid_x(&r[i]),
                    mid_x(&root)
                );
            }
            heights.push(cpu_height(&mut sim, &plan));
        }
        assert!(heights[0] > heights[1], "CPU text heights {heights:?}");
    });
}

// The tests below are of the value boxes. Unless a test says otherwise,
// the items come from `puron_core::panel::panel` with the readings of
// kinds.json, one of each class and family, all six pinned; the fan is
// the fourth item.

/// The identity of the fan reading of kinds.json.
const FAN_ID: &str = "fan/lm-sensors/k3";

/// The readings and the pinned list of kinds.json.
fn kinds_json() -> (Vec<RawReading>, Vec<String>) {
    let v: serde_json::Value = serde_json::from_str(&raw("kinds.json")).expect("parse kinds.json");
    let readings = serde_json::from_value(v["R"].clone()).expect("readings");
    let pins = serde_json::from_value(v["P"].clone()).expect("pinned list");
    (readings, pins)
}

/// The readings of kinds.json with the fan at `rpm`, or with no value
/// when `rpm` is `None`.
fn kinds_fan(rpm: Option<f64>) -> Vec<RawReading> {
    let (mut raw, _) = kinds_json();
    raw.iter_mut().find(|r| r.key == "k3").expect("fan").value = rpm;
    raw
}

/// The readings of kinds.json without the fan.
fn kinds_no_fan() -> Vec<RawReading> {
    let (mut raw, _) = kinds_json();
    raw.retain(|r| r.key != "k3");
    raw
}

/// The panels for `steps`, readings in turn, of the pins `pins` under
/// `s`, with each panel's state passed on to the next.
fn panels(steps: &[Vec<RawReading>], pins: &[String], s: &Settings) -> Vec<Panel> {
    let mut state = State::default();
    let mut out = Vec::new();
    for raw in steps {
        let p = puron_core::panel::panel(&menu::shown(raw, s), pins, s, &state);
        state = p.state.clone();
        out.push(p);
    }
    out
}

/// The panels of every pin of kinds.json with the fan at each of `rpms`
/// in turn, under the default settings with icons on.
fn fan_steps(rpms: &[f64]) -> Vec<Panel> {
    let steps: Vec<Vec<RawReading>> = rpms.iter().map(|r| kinds_fan(Some(*r))).collect();
    panels(&steps, &kinds_json().1, &settings(true))
}

/// The index in `plan.elements` of the text element of item `item`.
fn text_of(plan: &Plan, item: usize) -> usize {
    plan.elements
        .iter()
        .position(|e| matches!(e, Element::Text { item: i, .. } if *i == item))
        .unwrap_or_else(|| panic!("no text for item {item}"))
}

/// The button of `plan` at `place`, in a viewport 2000 × 200 px, with the
/// rectangles of the box and the value of item `item`'s text, and the
/// button's own rectangle.
struct Measured {
    button: Rectangle,
    rects: Vec<Rectangle>,
    boxed: Rectangle,
    value: Rectangle,
}

fn measure(plan: &Plan, place: &Place, item: usize) -> Measured {
    let mut sim = in_button(plan, place);
    let i = text_of(plan, item);
    Measured {
        button: bounds(&mut sim, Id::new("button")),
        rects: rects(&mut sim, plan),
        boxed: bounds(&mut sim, panel::element_id(i)),
        value: bounds(&mut sim, panel::value_id(i)),
    }
}

/// The widths of `texts`, each laid out alone as a text of `size` px, in
/// one simulator beside the button of `plan` at `place`.
fn widths_alone(plan: &Plan, place: &Place, texts: &[String], size: u16) -> Vec<f32> {
    let mut children: Vec<cosmic::Element<'static, ()>> =
        vec![container(plain_button(plan, place)).into()];
    for (k, t) in texts.iter().enumerate() {
        children.push(
            container(cosmic::widget::text(t.clone()).size(size))
                .id(Id::new(format!("alone{k}")))
                .into(),
        );
    }
    let all = cosmic::widget::column::with_children(children);
    let mut sim: Sim = Simulator::with_size(Default::default(), Size::new(2000.0, 600.0), all);
    (0..texts.len())
        .map(|k| bounds(&mut sim, Id::new(format!("alone{k}"))).width)
        .collect()
}

fn widest(widths: &[f32]) -> f32 {
    widths.iter().copied().fold(0.0, f32::max)
}

fn right_edge(r: &Rectangle) -> f32 {
    r.x + r.width
}

/// The box texts of each pin in the plan: for each class its box text
/// with its unit, then the texts for no value and for a missing value.
/// Without the fan's unit the fan's first text loses its unit. Under the
/// Esperanto test catalog every text, the unit's and the two others',
/// comes from that catalog.
#[test]
fn c_applet_panel_25() {
    puron_testkit::limit("C-applet.panel-25", LIMIT, || {
        let (raw, pins) = kinds_json();
        let boxes = |s: &Settings| {
            let p = puron_core::panel::panel(&menu::shown(&raw, s), &pins, s, &State::default());
            panel::plan(&p, &m_place(Orientation::Horizontal), s).boxes
        };
        let with = |first: &str, none: &str, missing: &str| {
            vec![first.to_string(), none.to_string(), missing.to_string()]
        };
        if std::env::var_os(CHILD).is_some() {
            puron_applet::i18n::start_with(puron_applet::i18n::test_catalog::eo(), |n| {
                std::env::var_os(n)
            });
            let eo = |first: &str| with(first, "EO N/A", "EO ⚠");
            assert_eq!(
                boxes(&settings(true)),
                [
                    eo("888EO °C"),
                    eo("888EO °C"),
                    eo("888EO °C"),
                    eo("8888EO  rpm"),
                    eo("+88.88EO V"),
                    eo("+888.88EO W"),
                ]
            );
            return;
        }
        let en = |first: &str| with(first, "N/A", "⚠");
        assert_eq!(
            boxes(&settings(true)),
            [
                en("888°C"),
                en("888°C"),
                en("888°C"),
                en("8888 rpm"),
                en("+88.88V"),
                en("+888.88W"),
            ]
        );
        let no_unit = Settings {
            show_rotation_rate_unit: false,
            ..settings(true)
        };
        assert_eq!(boxes(&no_unit)[3], en("8888"));
        run_child_eo("c_applet_panel_25");
    });
}

/// Runs `test` again in a fresh run of this test binary under the locale
/// `eo`, where the test chooses the Esperanto test catalog, and fails when
/// that run fails. The catalog can be chosen only once in a process.
fn run_child_eo(test: &str) {
    let mut cmd = puron_testkit::rerun_self(test);
    for v in puron_testkit::loc::VARS {
        cmd.env_remove(v);
    }
    for (k, v) in puron_testkit::loc::env("E1") {
        cmd.env(k, v);
    }
    let out = cmd.env(CHILD, "1").output().expect("run child");
    assert!(
        out.status.success(),
        "child {test}: {}\n{}{}",
        out.status,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The fan at 1234 rpm, then at 0, with the state passed on: the fan's
/// text element is as wide at 0 as at 1234.
#[test]
fn c_applet_panel_26() {
    puron_testkit::limit("C-applet.panel-26", LIMIT, || {
        let place = m_place(Orientation::Horizontal);
        let p = fan_steps(&[1234.0, 0.0]);
        let s = settings(true);
        let at_1234 = measure(&panel::plan(&p[0], &place, &s), &place, 3);
        let at_0 = measure(&panel::plan(&p[1], &place, &s), &place, 3);
        assert!(
            near(at_0.boxed.width, at_1234.boxed.width, 0.5),
            "fan box {} at 0, {} at 1234",
            at_0.boxed.width,
            at_1234.boxed.width
        );
    });
}

/// The fan at 1234, 12000 and 0 rpm in turn: its box is wider at 12000
/// than at 1234, and keeps that width at 0.
#[test]
fn c_applet_panel_27() {
    puron_testkit::limit("C-applet.panel-27", LIMIT, || {
        let place = m_place(Orientation::Horizontal);
        let s = settings(true);
        let w: Vec<f32> = fan_steps(&[1234.0, 12000.0, 0.0])
            .iter()
            .map(|p| measure(&panel::plan(p, &place, &s), &place, 3).boxed.width)
            .collect();
        assert!(w[1] > w[0], "fan box {} at 12000, {} at 1234", w[1], w[0]);
        assert!(
            near(w[2], w[1], 0.5),
            "fan box {} at 0, {} at 12000",
            w[2],
            w[1]
        );
    });
}

/// At a text size of 20 px, from the start state, each box is exactly as
/// wide as the widest of its box texts laid out alone at 20 px, under the
/// default settings and in Fahrenheit with decimals. With the defaults,
/// each temperature box is wider than its value, `40°C`, which has a digit
/// fewer than the box text.
#[test]
fn c_applet_panel_28() {
    puron_testkit::limit("C-applet.panel-28", LIMIT, || {
        let place = m_place(Orientation::Horizontal);
        let (raw, pins) = kinds_json();
        let defaults = sized(TextSize::Px20, TextSize::MatchPanel);
        let fahrenheit = Settings {
            temperature_unit: puron_core::settings::TemperatureUnit::Fahrenheit,
            show_decimals: true,
            ..defaults.clone()
        };
        for (case, s) in [("defaults", &defaults), ("Fahrenheit", &fahrenheit)] {
            let p = panels(std::slice::from_ref(&raw), &pins, s).remove(0);
            let plan = panel::plan(&p, &place, s);
            assert_eq!(plan.text_size, 20);
            for item in 0..p.items.len() {
                let m = measure(&plan, &place, item);
                let alone = widths_alone(&plan, &place, &plan.boxes[item], 20);
                assert!(
                    near(m.boxed.width, widest(&alone), 0.5),
                    "{case}, item {item}: box {} against texts {alone:?}",
                    m.boxed.width
                );
                if case == "defaults" && item < 3 {
                    assert!(
                        m.boxed.width > m.value.width,
                        "temperature {item}: box {} against value {}",
                        m.boxed.width,
                        m.value.width
                    );
                }
            }
        }
    });
}

/// Under the Esperanto test catalog, with the fan's unit hidden (box text
/// `8888`): the fan at 1000 rpm, then with no value, then with no reading
/// at all. The fan's box has the same width in the three cases, the width
/// of the widest of `8888` and the catalog's texts for no value and for a
/// missing value, each laid out alone; that is wider than `8888` alone.
#[test]
fn c_applet_panel_29() {
    puron_testkit::limit("C-applet.panel-29", LIMIT, || {
        if std::env::var_os(CHILD).is_none() {
            return run_child_eo("c_applet_panel_29");
        }
        puron_applet::i18n::start_with(puron_applet::i18n::test_catalog::eo(), |n| {
            std::env::var_os(n)
        });
        let place = m_place(Orientation::Horizontal);
        let s = Settings {
            show_rotation_rate_unit: false,
            ..settings(true)
        };
        let steps = [kinds_fan(Some(1000.0)), kinds_fan(None), kinds_no_fan()];
        let p = panels(&steps, &kinds_json().1, &s);
        // A pin with no line follows the others, so the fan is found by its
        // box text rather than by its place.
        let mut w = Vec::new();
        for p in &p {
            let plan = panel::plan(p, &place, &s);
            let fan = plan
                .boxes
                .iter()
                .position(|b| b.first().map(String::as_str) == Some("8888"))
                .expect("the fan's box texts");
            w.push(measure(&plan, &place, fan).boxed.width);
        }
        let plan = panel::plan(&p[0], &place, &s);
        let texts = ["8888", "EO N/A", "EO ⚠"].map(String::from).to_vec();
        assert_eq!(plan.boxes[3], texts);
        let alone = widths_alone(&plan, &place, &texts, plan.text_size);
        for (k, w) in w.iter().enumerate() {
            assert!(
                near(*w, widest(&alone), 0.5),
                "case {k}: box {w}, texts {alone:?}"
            );
        }
        assert!(widest(&alone) > alone[0], "texts {alone:?}");
    });
}

/// The fan at 0 rpm in its four-digit box: the value ends at the box's
/// right edge, and starts at least 1 px right of the box's left edge.
#[test]
fn c_applet_panel_30() {
    puron_testkit::limit("C-applet.panel-30", LIMIT, || {
        let place = m_place(Orientation::Horizontal);
        let p = fan_steps(&[0.0]);
        let m = measure(&panel::plan(&p[0], &place, &settings(true)), &place, 3);
        assert!(
            near(right_edge(&m.value), right_edge(&m.boxed), 0.5),
            "value right {}, box right {}",
            right_edge(&m.value),
            right_edge(&m.boxed)
        );
        assert!(
            m.value.x >= m.boxed.x + 1.0,
            "value left {}, box left {}",
            m.value.x,
            m.boxed.x
        );
    });
}

/// The fan at 1234 rpm, then at 0: the voltage's icon and text and the
/// power's icon and text, the four elements after the fan's text, start
/// where they started, and the button keeps its width.
#[test]
fn c_applet_panel_31() {
    puron_testkit::limit("C-applet.panel-31", LIMIT, || {
        let place = m_place(Orientation::Horizontal);
        let s = settings(true);
        let p = fan_steps(&[1234.0, 0.0]);
        let plan = panel::plan(&p[0], &place, &s);
        let fan = text_of(&plan, 3);
        assert_eq!(
            plan.elements.len(),
            fan + 5,
            "four elements after the fan's text"
        );
        let a = measure(&plan, &place, 3);
        let b = measure(&panel::plan(&p[1], &place, &s), &place, 3);
        for i in fan + 1..fan + 5 {
            assert!(
                near(b.rects[i].x, a.rects[i].x, 0.5),
                "element {i} left {} at 0, {} at 1234",
                b.rects[i].x,
                a.rects[i].x
            );
        }
        assert!(
            near(b.button.width, a.button.width, 0.5),
            "button {} at 0, {} at 1234",
            b.button.width,
            a.button.width
        );
    });
}

/// On a vertical panel, the fan pinned alone at 1234 rpm, then at 0: the
/// button keeps its width; the fan's box is centred across the button
/// within 1 px, and the value ends at the box's right edge. The button is
/// measured inside a container that shrinks to it, so that its width
/// follows its content.
#[test]
fn c_applet_panel_32() {
    puron_testkit::limit("C-applet.panel-32", LIMIT, || {
        let place = m_place(Orientation::Vertical);
        let s = settings(true);
        let steps = [kinds_fan(Some(1234.0)), kinds_fan(Some(0.0))];
        let p = panels(&steps, &[FAN_ID.to_string()], &s);
        let mut widths = Vec::new();
        for (k, p) in p.iter().enumerate() {
            let plan = panel::plan(p, &place, &s);
            assert_eq!(plan.orientation, Orientation::Vertical);
            let b = container(plain_button(&plan, &place))
                .width(Length::Shrink)
                .id(Id::new("button"));
            let mut sim: Sim =
                Simulator::with_size(Default::default(), Size::new(2000.0, 600.0), b);
            let button = bounds(&mut sim, Id::new("button"));
            let i = text_of(&plan, 0);
            let boxed = bounds(&mut sim, panel::element_id(i));
            let value = bounds(&mut sim, panel::value_id(i));
            assert!(
                button.width < 2000.0,
                "step {k}: the button fills the viewport"
            );
            assert!(
                near(mid_x(&boxed), mid_x(&button), 1.0),
                "step {k}: box centre {}, button centre {}",
                mid_x(&boxed),
                mid_x(&button)
            );
            assert!(
                near(right_edge(&value), right_edge(&boxed), 0.5),
                "step {k}: value right {}, box right {}",
                right_edge(&value),
                right_edge(&boxed)
            );
            widths.push(button.width);
        }
        assert!(near(widths[1], widths[0], 0.5), "button widths {widths:?}");
    });
}

/// A set of icons.json, whose readings each stand for one kind of device
/// and carry a short name, such as `cp` or `w1`.
fn icons_set(set: &str) -> Vec<RawReading> {
    puron_testkit::raw_sets("icons.json", |r: &mut RawReading, v| r.value = Some(v))
        .remove(set)
        .expect("X-raw-icons set")
}

/// The pinned list `one-each` of icons.json: one reading of each kind of
/// device, then a fan, a voltage and a power reading. Each is an
/// lm-sensors reading, given by its short name and the class word of its
/// identity.
const ONE_EACH: [(&str, &str); 10] = [
    ("temperature", "cp"),
    ("temperature", "ga"),
    ("temperature", "dn"),
    ("temperature", "w1"),
    ("temperature", "e1"),
    ("temperature", "m1"),
    ("temperature", "o1"),
    ("fan", "fm"),
    ("voltage", "vw"),
    ("power", "pa"),
];

/// The identities of the pinned list `one-each` in `raw`.
fn one_each(raw: &[RawReading]) -> Vec<String> {
    ONE_EACH
        .iter()
        .map(|(class, name)| {
            let r = raw
                .iter()
                .find(|r| r.name.as_deref() == Some(*name))
                .unwrap_or_else(|| panic!("reading {name}"));
            format!("{class}/lm-sensors/{}", r.key)
        })
        .collect()
}

/// The plan of the panel with icons on for the set `kinds` of icons.json
/// and the pinned list `one-each`, with the item index of each pin, in the
/// pinned list's order.
fn one_each_plan() -> (Plan, Vec<usize>) {
    let raw = icons_set("kinds");
    let pins = one_each(&raw);
    let s = settings(true);
    let shown = menu::shown(&raw, &s);
    let plan = plan_of(
        &puron_core::panel::panel(&shown, &pins, &s, &State::default()),
        Orientation::Horizontal,
    );
    // The items follow the popup's order, so a pin's item index is the
    // number of pins before it in that order.
    let place = |p: &String| shown.place(p).expect("pinned line");
    let items = pins
        .iter()
        .map(|p| pins.iter().filter(|q| place(q) < place(p)).count())
        .collect();
    (plan, items)
}

/// The name of the icon element of item `item`.
fn icon_of(plan: &Plan, item: usize) -> &'static str {
    plan.elements
        .iter()
        .find_map(|e| match e {
            Element::Icon { item: i, name } if *i == item => Some(*name),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no icon for item {item}"))
}

/// With one pin of each kind, each item's icon is the one of its kind:
/// the CPU chip, the GPU card, the drive, the Wi-Fi sign, the network
/// socket, the memory module, the thermometer for the other device, the
/// fan, and the lightning bolt for both voltage and power.
#[test]
fn c_applet_panel_33() {
    puron_testkit::limit("C-applet.panel-33", LIMIT, || {
        let (plan, items) = one_each_plan();
        let got: Vec<&str> = items.iter().map(|&i| icon_of(&plan, i)).collect();
        assert_eq!(
            got,
            [CPU, GPU, DRIVE, WIFI, WIRED, MEMORY, TEMP, FAN, VOLT, VOLT]
        );
    });
}

/// The file of icon `name` as `names.tsv` places it: Puron's own under
/// data/icons, a COSMIC one in the installed COSMIC theme.
fn icon_file(name: &str) -> PathBuf {
    let tsv = std::fs::read_to_string(puron_testkit::fixture("icons", "names.tsv"))
        .expect("read names.tsv");
    let line = tsv
        .lines()
        .map(|l| l.split('\t').collect::<Vec<_>>())
        .find(|f| f.len() == 3 && f[2] == name)
        .unwrap_or_else(|| panic!("{name} not in names.tsv"));
    match line[0] {
        "puron" => Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../data/icons/hicolor/scalable/status")
            .join(format!("{name}.svg")),
        "cosmic" => Path::new(COSMIC)
            .join("scalable")
            .join(line[1])
            .join(format!("{name}.svg")),
        other => panic!("source {other} of {name}"),
    }
}

/// The installed COSMIC icon theme, where the drive and network icons are.
const COSMIC: &str = "/usr/share/icons/Cosmic";

/// Fails with a host need when the COSMIC icon theme is not installed, so
/// that a missing theme is not taken for a missing icon.
fn need_cosmic_theme() {
    if !Path::new(COSMIC).is_dir() {
        println!("HOST NEED COSMIC icon theme at {COSMIC}");
        panic!("HOST NEED COSMIC icon theme at {COSMIC}");
    }
}

/// The seven temperature kinds get seven names, and no two of their
/// files hold the same bytes, so no two kinds share one drawing.
#[test]
fn c_applet_panel_34() {
    puron_testkit::limit("C-applet.panel-34", LIMIT, || {
        need_cosmic_theme();
        use menu::IconKind::*;
        let kinds = [
            GeneralTemperature,
            CpuTemperature,
            GpuTemperature,
            DriveTemperature,
            WifiTemperature,
            WiredNetworkTemperature,
            MemoryTemperature,
        ];
        let names: Vec<&str> = kinds.iter().map(|&k| panel::icon_name(k)).collect();
        let distinct: std::collections::BTreeSet<&str> = names.iter().copied().collect();
        assert_eq!(distinct.len(), 7, "{names:?}");
        let bytes: Vec<Vec<u8>> = names
            .iter()
            .map(|n| {
                let f = icon_file(n);
                std::fs::read(&f).unwrap_or_else(|e| panic!("read {}: {e}", f.display()))
            })
            .collect();
        let mut pairs = 0;
        for a in 0..7 {
            for b in a + 1..7 {
                assert_ne!(bytes[a], bytes[b], "{} and {}", names[a], names[b]);
                pairs += 1;
            }
        }
        assert_eq!(pairs, 21);
    });
}

/// The CPU and memory icons are Puron's own files: a 16 by 16 view box,
/// one fill color, no text and no raster image, and the install step puts
/// each under the hicolor theme of a temporary root. The Wi-Fi and wired
/// network icons are the COSMIC theme's, and the theme has both. Each
/// name is the one that the panel looks up.
#[test]
fn c_applet_panel_35() {
    puron_testkit::limit("C-applet.panel-35", LIMIT, || {
        need_cosmic_theme();
        use menu::IconKind::*;
        assert_eq!(panel::icon_name(CpuTemperature), CPU);
        assert_eq!(panel::icon_name(MemoryTemperature), MEMORY);
        assert_eq!(panel::icon_name(WifiTemperature), WIFI);
        assert_eq!(panel::icon_name(WiredNetworkTemperature), WIRED);
        let tsv = std::fs::read_to_string(puron_testkit::fixture("icons", "names.tsv"))
            .expect("read names.tsv");
        for line in [
            format!("puron\tstatus\t{CPU}"),
            format!("puron\tstatus\t{MEMORY}"),
            format!("cosmic\tdevices\t{WIFI}"),
            format!("cosmic\tdevices\t{WIRED}"),
        ] {
            assert!(tsv.lines().any(|l| l == line), "{line:?} in names.tsv");
        }
        let root = scratch("c_applet_panel_35-root");
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let out = std::process::Command::new("make")
            .arg("-s")
            .arg("-C")
            .arg(&repo)
            .arg("install-icons")
            .arg(format!("DESTDIR={}", root.display()))
            .arg("PREFIX=/usr")
            .env_remove("MAKEFLAGS")
            .output()
            .expect("run make");
        assert!(
            out.status.success(),
            "make install-icons: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        for name in [CPU, MEMORY] {
            let f = icon_file(name);
            let svg =
                std::fs::read_to_string(&f).unwrap_or_else(|e| panic!("read {}: {e}", f.display()));
            assert!(svg.contains(r#"viewBox="0 0 16 16""#), "{name}: view box");
            let fills: std::collections::BTreeSet<&str> = svg
                .match_indices("fill=\"")
                .map(|(at, m)| {
                    let rest = &svg[at + m.len()..];
                    &rest[..rest.find('"').expect("closing quote")]
                })
                .filter(|v| *v != "none")
                .collect();
            assert_eq!(fills.len(), 1, "{name}: fill values {fills:?}");
            assert!(!svg.contains("<text"), "{name}: a text element");
            assert!(!svg.contains("<image"), "{name}: an image element");
            let installed = root.join(format!(
                "usr/share/icons/hicolor/scalable/status/{name}.svg"
            ));
            assert!(
                installed.is_file(),
                "not installed: {}",
                installed.display()
            );
        }
        let _ = std::fs::remove_dir_all(&root);
        for name in [WIFI, WIRED] {
            let f = Path::new(COSMIC).join(format!("scalable/devices/{name}.svg"));
            assert!(f.is_file(), "missing {}", f.display());
        }
    });
}

/// On a horizontal panel of size M, with one pin of each kind, the icons
/// of the CPU, Wi-Fi, wired network and memory pins are each as large as
/// the icon size that libcosmic gives for M, and each is drawn symbolic:
/// only the foreground color and its blends with the background, and at
/// least one pixel of the foreground.
#[test]
fn c_applet_panel_36() {
    puron_testkit::limit("C-applet.panel-36", LIMIT, || {
        if in_icon_child("c_applet_panel_36") {
            return;
        }
        let (plan, items) = one_each_plan();
        // Ten items are wider than the usual window, which would leave the
        // last icons no room at all.
        let mut sim = simulate_along(&plan, 2.0 * LONG);
        let r = rects(&mut sim, &plan);
        let (px, bg, fg) = snapshot(&mut sim, "c_applet_panel_36");
        let size = m_icon_size();
        // The places of cp, w1, e1 and m1 in the pinned list `one-each`.
        for pin in [0, 3, 4, 5] {
            let (i, name) = plan
                .elements
                .iter()
                .enumerate()
                .find_map(|(i, e)| match e {
                    Element::Icon { item, name } if *item == items[pin] => Some((i, *name)),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("no icon for pin {pin}"));
            assert!(near(r[i].width, size, 0.5), "{name} width {}", r[i].width);
            assert!(
                near(r[i].height, size, 0.5),
                "{name} height {}",
                r[i].height
            );
            assert_symbolic(&px, &r[i], bg, fg, name);
        }
    });
}

/// The pin set P2 pins nothing, so the panel shows the empty-state item.
/// With panel icons on and then off, its plan is one icon element named
/// after Puron's symbolic app icon, and the icon file of that name is in
/// the repository, where `make install` takes it from.
#[test]
fn c_tests_41() {
    puron_testkit::limit("C-tests-41", LIMIT, || {
        let p2 = pinned("P2");
        assert!(p2.is_empty());
        for icons in [true, false] {
            let plan = plan_of(&core_panel(&capture(), &p2, icons), Orientation::Horizontal);
            assert_eq!(kinds(&plan), [format!("0 icon {EMPTY}")], "icons {icons}");
            assert_eq!(names(&plan), [EMPTY], "icons {icons}");
        }
        let file = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../data/icons/hicolor/symbolic/apps")
            .join(format!("{EMPTY}.svg"));
        assert!(file.is_file(), "{} is missing", file.display());
    });
}

// Kind labels: a short word beside each icon that names the kind of
// device a reading comes from, such as "CPU" or "NVMe", so that two
// items with the same icon can be told apart on the panel.

/// The settings with kind labels on, and icons on or off.
fn labelled(icons: bool) -> Settings {
    Settings {
        show_panel_icons: icons,
        show_panel_labels: true,
        ..Settings::default()
    }
}

/// The plan at `place` of the pins `pins` over the readings `raw` under
/// `s`, from the start state.
fn plan_at(raw: &[RawReading], pins: &[String], s: &Settings, place: &Place) -> Plan {
    let p = puron_core::panel::panel(&menu::shown(raw, s), pins, s, &State::default());
    panel::plan(&p, place, s)
}

/// The item index of each pin of `pins`, in the pinned list's order. The
/// items follow the popup's order, so a pin's item index is the number
/// of pins before it in that order.
fn items_of(raw: &[RawReading], pins: &[String], s: &Settings) -> Vec<usize> {
    let shown = menu::shown(raw, s);
    let place = |p: &String| shown.place(p).expect("pinned line");
    pins.iter()
        .map(|p| pins.iter().filter(|q| place(q) < place(p)).count())
        .collect()
}

fn item_of(e: &Element) -> usize {
    match e {
        Element::Icon { item, .. }
        | Element::Slot { item }
        | Element::Label { item, .. }
        | Element::Text { item, .. } => *item,
    }
}

/// The index in `plan.elements` of the element of item `item` that
/// `which` picks.
fn find(plan: &Plan, item: usize, which: fn(&Element) -> bool) -> Option<usize> {
    plan.elements
        .iter()
        .position(|e| item_of(e) == item && which(e))
}

fn is_icon(e: &Element) -> bool {
    matches!(e, Element::Icon { .. } | Element::Slot { .. })
}

fn is_label(e: &Element) -> bool {
    matches!(e, Element::Label { .. })
}

/// The text of the label element of item `item`, if it has one.
fn label_text(plan: &Plan, item: usize) -> Option<String> {
    plan.elements.iter().find_map(|e| match e {
        Element::Label { item: i, text } if *i == item => Some(text.clone()),
        _ => None,
    })
}

/// The kind label of each pin of `ONE_EACH`, in its order: the fan, the
/// voltage, the power and the device that Puron does not tell apart have
/// none.
const ONE_EACH_LABELS: [Option<&str>; 10] = [
    Some("CPU"),
    Some("GPU"),
    Some("NVMe"),
    Some("Wi-Fi"),
    Some("LAN"),
    Some("RAM"),
    None,
    None,
    None,
    None,
];

/// The readings of the set `kinds` of icons.json and the pinned list
/// `one-each`.
fn one_each_pins() -> (Vec<RawReading>, Vec<String>) {
    let raw = icons_set("kinds");
    let pins = one_each(&raw);
    (raw, pins)
}

/// The identity of the reading of a labels.json set whose name ends with
/// the word `short`, such as `n1`.
fn labels_id(raw: &[RawReading], short: &str) -> String {
    let r = raw
        .iter()
        .find(|r| {
            r.name
                .as_deref()
                .and_then(|n| n.split_whitespace().last())
                .is_some_and(|last| last == short)
        })
        .unwrap_or_else(|| panic!("reading {short}"));
    let class = match r.kind {
        Some(Kind::Fan) => "fan",
        Some(Kind::Voltage) => "voltage",
        Some(Kind::Power) => "power",
        _ => "temperature",
    };
    format!("{class}/{}/{}", r.provider.word(), r.key)
}

/// The set `drives` of labels.json and the pinned list `three-drives`:
/// two NVMe drives of one model and size, and one of another size.
fn three_drives() -> (Vec<RawReading>, Vec<String>) {
    let raw = puron_testkit::raw_sets("labels.json", |r: &mut RawReading, v| r.value = Some(v))
        .remove("drives")
        .expect("X-raw-labels set");
    let pins = ["n1", "n2", "n3"]
        .iter()
        .map(|n| labels_id(&raw, n))
        .collect();
    (raw, pins)
}

/// With kind labels on and one pin of each kind, each item shows its
/// icon, then its kind label for the six kinds of device that have one,
/// then its value; the fan, the voltage, the power and the other device
/// show no label. No item has a number.
#[test]
fn c_applet_panel_37() {
    puron_testkit::limit("C-applet.panel-37", LIMIT, || {
        let (raw, pins) = one_each_pins();
        let s = labelled(true);
        let plan = plan_at(&raw, &pins, &s, &m_place(Orientation::Horizontal));
        let items: Vec<usize> = plan.elements.iter().map(item_of).collect();
        assert!(items.windows(2).all(|w| w[0] <= w[1]), "items in order");
        for (k, item) in items_of(&raw, &pins, &s).into_iter().enumerate() {
            let got: Vec<String> = plan
                .elements
                .iter()
                .filter(|e| item_of(e) == item)
                .map(|e| match e {
                    Element::Icon { .. } => "icon".to_string(),
                    Element::Slot { .. } => "slot".to_string(),
                    Element::Label { text, .. } => format!("label {text}"),
                    Element::Text { .. } => "text".to_string(),
                })
                .collect();
            let want: Vec<String> = match ONE_EACH_LABELS[k] {
                Some(l) => vec!["icon".into(), format!("label {l}"), "text".into()],
                None => vec!["icon".into(), "text".into()],
            };
            assert_eq!(got, want, "pin {}", pins[k]);
        }
        assert!(plan.indexes.iter().all(Option::is_none), "no index");
    });
}

/// The gaps of a horizontal panel with kind labels on, measured on the
/// content alone.
struct Gaps {
    /// From the content's left edge to the first icon.
    first_icon: Vec<f32>,
    /// From each box to the icon of the next item.
    box_icon: Vec<f32>,
    /// From each icon to the label after it.
    icon_label: Vec<f32>,
    /// From each label to its box.
    label_box: Vec<f32>,
    /// From each icon with no label to its box.
    icon_box: Vec<f32>,
    /// From the last element's right edge to the content's right edge.
    after_last: f32,
}

/// The gaps of `plan`, laid out in a viewport wide enough for every item
/// at the largest panel size, so that no item is squeezed.
fn gaps(plan: &Plan) -> Gaps {
    let content = container(panel::view::<()>(plan)).id(Id::new("root"));
    let mut sim: Sim = Simulator::with_size(Default::default(), Size::new(6000.0, 200.0), content);
    let root = bounds(&mut sim, Id::new("root"));
    let r = rects(&mut sim, plan);
    let mut g = Gaps {
        first_icon: Vec::new(),
        box_icon: Vec::new(),
        icon_label: Vec::new(),
        label_box: Vec::new(),
        icon_box: Vec::new(),
        after_last: 0.0,
    };
    let mut end = root.x;
    for (i, e) in plan.elements.iter().enumerate() {
        let gap = r[i].x - end;
        let prev = i.checked_sub(1).map(|p| &plan.elements[p]);
        match (prev, e) {
            (None, e) if is_icon(e) => g.first_icon.push(gap),
            (Some(p), e) if is_text(p) && is_icon(e) => g.box_icon.push(gap),
            (Some(p), e) if is_icon(p) && is_label(e) => g.icon_label.push(gap),
            (Some(p), e) if is_label(p) && is_text(e) => g.label_box.push(gap),
            (Some(p), e) if is_icon(p) && is_text(e) => g.icon_box.push(gap),
            _ => {}
        }
        end = r[i].x + r[i].width;
    }
    g.after_last = root.x + root.width - end;
    g
}

fn all_near(values: &[f32], want: f32) -> bool {
    !values.is_empty() && values.iter().all(|v| near(*v, want, 0.5))
}

/// With kind labels and icons on, at panel sizes XS, M and XL: the first
/// icon starts 9 px after the content's start, each other icon 13 px
/// after the box before it, a label starts 6 px after its icon, a box
/// 12 px after its label, and the box of an item with no label 6 px after
/// its icon. Nothing follows the last box.
#[test]
fn c_applet_panel_38() {
    puron_testkit::limit("C-applet.panel-38", LIMIT, || {
        let (raw, pins) = one_each_pins();
        let s = labelled(true);
        for size in [PanelSize::XS, PanelSize::M, PanelSize::XL] {
            let place = place(size.clone(), PanelType::Panel, Orientation::Horizontal);
            let g = gaps(&plan_at(&raw, &pins, &s, &place));
            assert!(
                all_near(&g.first_icon, 9.0),
                "{size:?}: before the first icon {:?}",
                g.first_icon
            );
            assert!(
                all_near(&g.box_icon, 13.0),
                "{size:?}: box to next icon {:?}",
                g.box_icon
            );
            assert!(
                near(g.after_last, 0.0, 0.5),
                "{size:?}: after the last box {}",
                g.after_last
            );
            assert!(
                all_near(&g.icon_label, 6.0),
                "{size:?}: icon to label {:?}",
                g.icon_label
            );
            assert!(
                all_near(&g.label_box, 12.0),
                "{size:?}: label to box {:?}",
                g.label_box
            );
            assert!(
                all_near(&g.icon_box, 6.0),
                "{size:?}: icon to box {:?}",
                g.icon_box
            );
        }
    });
}

/// With kind labels on, the fan at 1234 rpm and then at 0, the state
/// passed on: at 0 the value sits at the left of its box, which keeps the
/// width of 1234, so its right edge is short of the box's right edge.
#[test]
fn c_applet_panel_39() {
    puron_testkit::limit("C-applet.panel-39", LIMIT, || {
        let place = m_place(Orientation::Horizontal);
        let steps = [kinds_fan(Some(1234.0)), kinds_fan(Some(0.0))];
        let s = labelled(true);
        let p = panels(&steps, &kinds_json().1, &s);
        let at_0 = measure(&panel::plan(&p[1], &place, &s), &place, 3);
        let (v, b) = (at_0.value, at_0.boxed);
        assert!(near(v.x, b.x, 0.5), "value {v:?} box {b:?}");
        assert!(
            v.x + v.width <= b.x + b.width - 1.0,
            "value {v:?} box {b:?}"
        );
    });
}

/// With kind labels on and icons off: the first label starts 4 px after
/// the content's start, each box 12 px after its label, each box ends
/// 13 px before the next item's first element, and the last box ends 4 px
/// before the content's end.
#[test]
fn c_applet_panel_40() {
    puron_testkit::limit("C-applet.panel-40", LIMIT, || {
        let (raw, pins) = one_each_pins();
        let plan = plan_at(
            &raw,
            &pins,
            &labelled(false),
            &m_place(Orientation::Horizontal),
        );
        assert_eq!(label_text(&plan, 0).as_deref(), Some("CPU"), "first label");
        let mut sim = content_alone(&plan);
        let root = bounds(&mut sim, Id::new("root"));
        let r = rects(&mut sim, &plan);
        assert!(near(r[0].x - root.x, 4.0, 0.5), "CPU label {:?}", r[0]);
        let mut boxes = 0;
        for i in 1..plan.elements.len() {
            let gap = r[i].x - (r[i - 1].x + r[i - 1].width);
            let (prev, e) = (&plan.elements[i - 1], &plan.elements[i]);
            if is_label(prev) && is_text(e) {
                assert!(near(gap, 12.0, 0.5), "label to box {gap} at {i}");
                boxes += 1;
            }
            if is_text(prev) {
                assert!(near(gap, 13.0, 0.5), "box to next item {gap} at {i}");
            }
        }
        assert_eq!(boxes, 6, "six labels");
        let last = r[plan.elements.len() - 1];
        let after = root.x + root.width - (last.x + last.width);
        assert!(near(after, 4.0, 0.5), "after the last box {after}");
    });
}

/// With kind labels and icons on, three NVMe drives of which two read the
/// same: those two carry the numbers 1 and 2 on their icons, the third
/// none, and the labels read `NVMe`, `NVMe` and `NVMe 2000GB`. Each number
/// sits in the bottom-right corner of its icon, no higher than the icon,
/// and moves no label.
#[test]
fn c_applet_panel_41() {
    puron_testkit::limit("C-applet.panel-41", LIMIT, || {
        let (raw, pins) = three_drives();
        let s = labelled(true);
        let place = m_place(Orientation::Horizontal);
        let plan = plan_at(&raw, &pins, &s, &place);
        let items = items_of(&raw, &pins, &s);
        let labels: Vec<Option<String>> = items.iter().map(|i| label_text(&plan, *i)).collect();
        assert_eq!(
            labels,
            [
                Some("NVMe".into()),
                Some("NVMe".into()),
                Some("NVMe 2000GB".into())
            ]
        );
        let indexes: Vec<Option<usize>> = items.iter().map(|i| plan.indexes[*i]).collect();
        assert_eq!(indexes, [Some(1), Some(2), None]);
        let mut sim = content_alone(&plan);
        for item in &items[..2] {
            let icon = find(&plan, *item, is_icon).expect("icon");
            let square = bounds(&mut sim, panel::element_id(icon));
            let pill = bounds(&mut sim, panel::index_id(icon));
            assert!(
                near(pill.x + pill.width, square.x + square.width, 0.5)
                    && near(pill.y + pill.height, square.y + square.height, 0.5),
                "pill {pill:?} square {square:?}"
            );
            assert!(pill.height <= f32::from(plan.icon_size), "pill {pill:?}");
        }
        let g = gaps(&plan);
        assert!(
            all_near(&g.icon_label, 6.0),
            "icon to label {:?}",
            g.icon_label
        );
    });
}

/// With kind labels on and icons off, the two drives that read the same
/// carry their numbers in the label text: `NVMe 1`, `NVMe 2` and
/// `NVMe 2000GB`, and no number is drawn apart.
#[test]
fn c_applet_panel_42() {
    puron_testkit::limit("C-applet.panel-42", LIMIT, || {
        let (raw, pins) = three_drives();
        let s = labelled(false);
        let plan = plan_at(&raw, &pins, &s, &m_place(Orientation::Horizontal));
        let labels: Vec<Option<String>> = items_of(&raw, &pins, &s)
            .iter()
            .map(|i| label_text(&plan, *i))
            .collect();
        assert_eq!(
            labels,
            [
                Some("NVMe 1".into()),
                Some("NVMe 2".into()),
                Some("NVMe 2000GB".into())
            ]
        );
        assert!(plan.indexes.iter().all(Option::is_none), "no number apart");
    });
}

/// With kind labels and icons on, on a vertical panel at size M: each
/// labelled item is a column of icon, label and box, the label 5 px under
/// its icon and the box right under its label, each centred in the
/// button, and the button as wide as its widest element and its padding.
#[test]
fn c_applet_panel_43() {
    puron_testkit::limit("C-applet.panel-43", LIMIT, || {
        let (raw, pins) = one_each_pins();
        let s = labelled(true);
        let place = m_place(Orientation::Vertical);
        let plan = plan_at(&raw, &pins, &s, &place);
        // A viewport long enough along the panel for the ten items.
        let b = container(plain_button(&plan, &place)).id(Id::new("button"));
        let mut sim: Sim = Simulator::with_size(Default::default(), Size::new(200.0, 3000.0), b);
        let button = bounds(&mut sim, Id::new("button"));
        let r = rects(&mut sim, &plan);
        let mut labelled_items = 0;
        for item in 0..plan.boxes.len() {
            let Some(l) = find(&plan, item, is_label) else {
                continue;
            };
            labelled_items += 1;
            let i = find(&plan, item, is_icon).expect("icon");
            let b = find(&plan, item, is_text).expect("box");
            assert!(i < l && l < b, "item {item}: icon, label, box");
            assert!(
                near(r[l].y, r[i].y + r[i].height + 5.0, 0.5),
                "item {item}: label {:?} icon {:?}",
                r[l],
                r[i]
            );
            assert!(
                near(r[b].y, r[l].y + r[l].height, 0.5),
                "item {item}: box {:?} label {:?}",
                r[b],
                r[l]
            );
            for k in [l, b] {
                assert!(
                    near(mid_x(&r[k]), mid_x(&button), 1.0),
                    "item {item}: {:?} off centre",
                    r[k]
                );
            }
        }
        assert_eq!(labelled_items, 6);
        for w in r.windows(2) {
            assert!(
                w[1].y >= w[0].y + w[0].height - 0.5,
                "{:?} over {:?}",
                w[1],
                w[0]
            );
        }
        let widest = r.iter().map(|r| r.width).fold(0.0, f32::max);
        let across = 2.0 * f32::from(place.padding_across);
        assert!(
            near(button.width - across, widest, 0.5),
            "button {button:?} widest {widest}"
        );
    });
}

/// With kind labels on, at panel text size 24 px and then 10 px: each
/// label is as high as its value's box, so it is drawn in the value's
/// size; the labels are higher at 24 px than at 10 px; and the gaps
/// around them do not change with the size.
#[test]
fn c_applet_panel_44() {
    puron_testkit::limit("C-applet.panel-44", LIMIT, || {
        let (raw, pins) = one_each_pins();
        let place = m_place(Orientation::Horizontal);
        let mut heights = Vec::new();
        let mut all_gaps = Vec::new();
        for size in [TextSize::Px24, TextSize::Px10] {
            let s = Settings {
                panel_text_size: size,
                ..labelled(true)
            };
            let plan = plan_at(&raw, &pins, &s, &place);
            let mut sim = content_alone(&plan);
            let r = rects(&mut sim, &plan);
            for item in 0..plan.boxes.len() {
                if let Some(l) = find(&plan, item, is_label) {
                    let b = find(&plan, item, is_text).expect("box");
                    assert!(
                        near(r[l].height, r[b].height, 0.5),
                        "{size:?} item {item}: label {:?} box {:?}",
                        r[l],
                        r[b]
                    );
                }
            }
            let cpu = find(&plan, 0, is_label).expect("CPU label");
            heights.push(r[cpu].height);
            let g = gaps(&plan);
            all_gaps.push([
                g.first_icon,
                g.box_icon,
                g.icon_label,
                g.label_box,
                g.icon_box,
            ]);
        }
        assert!(heights[0] > heights[1], "CPU label heights {heights:?}");
        for (a, b) in all_gaps[0].iter().zip(&all_gaps[1]) {
            assert_eq!(a.len(), b.len());
            assert!(
                a.iter().zip(b).all(|(x, y)| near(*x, *y, 0.5)),
                "gaps {a:?} {b:?}"
            );
        }
    });
}

/// The hover text that the popup's plan gives each pin: the heading of
/// the device whose lines hold the pin's line, a line break and the
/// line's text without the mark of the default line, or the line's text
/// alone when no device heading is over it.
fn popup_hovers(raw: &[RawReading], pins: &[String], s: &Settings) -> BTreeMap<String, String> {
    let m = menu::menu(&menu::shown(raw, s), s, Report::Answered, None, false);
    let plan = popup::plan(&m, pins, m_icon_size() as u16);
    let mut device: Option<String> = None;
    let mut out = BTreeMap::new();
    for e in &plan.entries {
        match e {
            Drawn::Section { .. } | Drawn::Separator(_) => device = None,
            Drawn::Device { text, .. } => device = Some(text.clone()),
            Drawn::Line(l) if pins.contains(&l.identity) => {
                let line = l.text.trim_end_matches(" (default)").to_string();
                let text = match &device {
                    Some(h) => format!("{h}\n{line}"),
                    None => line,
                };
                out.insert(l.identity.clone(), text);
            }
            _ => {}
        }
    }
    out
}

/// The drives of the reference machine with the pins of a new install
/// and the CPU fan, in Fahrenheit: each item's hover text is its device
/// heading and its popup line, without the default mark, and the fan's is
/// its line alone. The texts stay the same with kind labels off and with
/// icons off. With nothing pinned, the empty-state item has none.
#[test]
fn c_applet_panel_45() {
    puron_testkit::limit("C-applet.panel-45", LIMIT, || {
        let raw = puron_testkit::raw_sets("drives.json", |r: &mut RawReading, v| r.value = Some(v))
            .remove("example")
            .expect("X-raw-drives set");
        let s = Settings {
            temperature_unit: TemperatureUnit::Fahrenheit,
            ..labelled(true)
        };
        let shown = menu::shown(&raw, &s);
        let mut pins = shown.new_install_pins();
        let fan = shown
            .others
            .iter()
            .find(|l| l.class == Class::Fan)
            .expect("the CPU fan");
        pins.push(fan.identity.clone());
        let want = popup_hovers(&raw, &pins, &s);
        assert_eq!(want.len(), pins.len(), "a popup line for each pin");
        assert!(!want[&fan.identity].contains('\n'), "fan has no heading");
        let place = m_place(Orientation::Horizontal);
        let off = Settings {
            show_panel_labels: false,
            ..s.clone()
        };
        let no_icons = Settings {
            show_panel_icons: false,
            ..s.clone()
        };
        for (name, s) in [
            ("labels on", &s),
            ("labels off", &off),
            ("icons off", &no_icons),
        ] {
            let plan = plan_at(&raw, &pins, s, &place);
            for (pin, item) in pins.iter().zip(items_of(&raw, &pins, s)) {
                assert_eq!(
                    plan.hovers[item].as_ref(),
                    Some(&want[pin]),
                    "{name}: {pin}"
                );
            }
        }
        let empty = plan_at(&raw, &pinned("P2"), &s, &place);
        assert_eq!(empty.hovers, [None], "empty state");
    });
}

/// The messages of the hover test's button: the press that opens the
/// popup, and the surface actions of the hover texts.
#[derive(Clone)]
enum Tip {
    Open,
    Surface(cosmic::surface::Action<Tip>),
}

type TipSim = Simulator<'static, Tip, Theme, cosmic::Renderer>;

/// A simulator holding the whole panel button of `plan`, horizontal at
/// size M, with the popup open or closed.
fn tip_sim(plan: &Plan, popup_open: bool) -> TipSim {
    let context = Context::default();
    let hovering = panel::Hovering {
        context: &context,
        popup_open,
        on_surface: Tip::Surface,
    };
    let place = m_place(Orientation::Horizontal);
    let b = panel::button(plan, &place, Tip::Open, &hovering);
    Simulator::with_size(Default::default(), Size::new(2000.0, 200.0), b)
}

fn tip_bounds(sim: &mut TipSim, id: Id) -> Rectangle {
    sim.find(selector::id(id.clone()))
        .unwrap_or_else(|e| panic!("find {id:?}: {e:?}"))
        .bounds()
}

/// Moves the cursor of a fresh button to the center of the label of
/// item `item`, and returns the item's laid-out rectangle with the
/// messages that the move made.
fn hover(plan: &Plan, item: usize, popup_open: bool) -> (Rectangle, Vec<Tip>) {
    use cosmic::iced::{mouse, Event};
    let mut sim = tip_sim(plan, popup_open);
    let label = find(plan, item, is_label).expect("a label");
    let at = tip_bounds(&mut sim, panel::element_id(label)).center();
    let rect = tip_bounds(&mut sim, panel::item_id(item));
    sim.point_at(at);
    sim.simulate([Event::Mouse(mouse::Event::CursorMoved { position: at })]);
    (rect, sim.into_messages().collect())
}

/// Runs the delayed task of a hover's surface action to its end, as
/// libcosmic would, and returns the anchor rectangle of each tooltip
/// popup that it opens. The task waits for the tooltip's delay and opens
/// the popup only while the cursor is still over the item, which it is:
/// nothing moves it after the hover.
fn opened_anchors(action: &cosmic::surface::Action<Tip>) -> Vec<Rectangle<i32>> {
    use cosmic::iced::executor::Default as Runtime;
    use cosmic::iced::futures::StreamExt;
    use cosmic::iced::platform_specific::runtime::wayland::popup::SctkPopupSettings;
    use cosmic::iced::runtime::{task, Action};
    type MakeSettings = Box<dyn Fn() -> SctkPopupSettings + Send + Sync>;
    let cosmic::surface::Action::Task(make_task) = action else {
        return Vec::new();
    };
    let Some(stream) = task::into_stream(make_task()) else {
        return Vec::new();
    };
    let runtime = Runtime::new().expect("an executor");
    let outputs: Vec<_> = runtime.block_on(stream.collect());
    outputs
        .into_iter()
        .filter_map(|a| match a {
            Action::Output(cosmic::surface::Action::Popup(settings, _, _)) => {
                let make = (**settings)
                    .downcast_ref::<MakeSettings>()
                    .expect("popup settings");
                Some(make().positioner.anchor_rect)
            }
            _ => None,
        })
        .collect()
}

/// The anchors of the tooltip popups that the messages `messages` open.
fn tooltips(messages: &[Tip]) -> Vec<Rectangle<i32>> {
    messages
        .iter()
        .flat_map(|m| match m {
            Tip::Surface(a) => opened_anchors(a),
            Tip::Open => Vec::new(),
        })
        .collect()
}

fn whole_near(anchor: &Rectangle<i32>, r: &Rectangle) -> bool {
    let close = |a: i32, b: f32| (a as f32 - b.round()).abs() <= 1.0;
    close(anchor.x, r.x)
        && close(anchor.y, r.y)
        && close(anchor.width, r.width)
        && close(anchor.height, r.height)
}

/// With kind labels on and one pin of each kind on a horizontal panel,
/// a hover over the first item's label and then over the second's each
/// open one tooltip, anchored to that item's own rectangle, so the two
/// anchors differ. A click on the second item's label still gives the
/// button's press. With the popup open, a hover opens no tooltip.
#[test]
fn c_applet_panel_46() {
    puron_testkit::limit("C-applet.panel-46", LIMIT, || {
        let (raw, pins) = one_each_pins();
        let s = labelled(true);
        let plan = plan_at(&raw, &pins, &s, &m_place(Orientation::Horizontal));
        let mut anchors = Vec::new();
        for item in [0, 1] {
            let (rect, messages) = hover(&plan, item, false);
            let opened = tooltips(&messages);
            assert_eq!(opened.len(), 1, "item {item}: one tooltip opens");
            assert!(
                whole_near(&opened[0], &rect),
                "item {item}: anchor {:?}, item {rect:?}",
                opened[0]
            );
            anchors.push(opened[0]);
        }
        assert_ne!(anchors[0], anchors[1], "two items, two anchors");

        let mut sim = tip_sim(&plan, false);
        let label = find(&plan, 1, is_label).expect("a label");
        sim.click(selector::id(panel::element_id(label)))
            .expect("the second label");
        let messages: Vec<Tip> = sim.into_messages().collect();
        assert!(
            messages.iter().any(|m| matches!(m, Tip::Open)),
            "the click opens the popup"
        );

        let (_, messages) = hover(&plan, 0, true);
        assert!(tooltips(&messages).is_empty(), "no tooltip over the popup");
        assert!(
            !messages.iter().any(|m| matches!(m, Tip::Surface(_))),
            "no surface action with the popup open"
        );
    });
}
