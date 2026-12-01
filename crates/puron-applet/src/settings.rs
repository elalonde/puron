//! The popup's Settings page: what it shows, how its controls change the
//! settings, and the page drawn from it. The page is the popup's third
//! page: the entry "Settings" of the temperatures shows it, and its
//! "Back" returns, as for the About page.
//!
//! The page has 21 items in five sections. Items 1 to 20 are numbered
//! from 1 in the order they are shown; "Show Label on Panel", added
//! later, has the number 21 although it is shown third, so that the
//! other items kept their numbers. Messages and the tables below address
//! items by number. `plan` describes the page as data, which the tests
//! read without a display, and `view` turns a plan into widgets.
//!
//! After the five sections comes the Defaults card. Its one row has the
//! button "Restore…", which first asks in place of the row; its "Restore"
//! removes every stored setting and the pinned sensors, so that Puron is
//! as on a new install, and the row then says so until the page is left.
//! The card is not an item: it has no number and no setting of its own.
//!
//! The page holds no state of its own. `app::App` keeps the values the
//! controls show and the text being typed into the number field, and
//! hands them to `edit` and `leave`, which say what to store. A stored
//! value is applied only when the settings watch reports it, as a change
//! made by another program is, so a change is never applied twice and a
//! store that fails is never applied.

use cosmic::iced::widget::text::Wrapping;
use cosmic::iced::{Alignment, Length};
use cosmic::widget::{
    button, column, container, divider, dropdown, icon, row, scrollable, settings, text,
    text_input, toggler, tooltip, Id,
};
use puron_config::Value;
use puron_core::rows::{drive_chip, Provider};
use puron_core::settings::{
    Settings, TemperatureUnit, TextSize, POLL_INTERVAL_MAX, POLL_INTERVAL_MIN,
};
use puron_engine::engine::Snapshot;

use crate::about::{self, Package, Source, BACK_ICON};
use crate::look::{self, Role, TextStyle};
use crate::popup::{padded, Event, Reply, PAGE_SIDE_PADDING};

/// The icon name of the number field's − button.
pub const MINUS_ICON: &str = "list-remove-symbolic";
/// The icon name of the number field's + button.
pub const PLUS_ICON: &str = "list-add-symbolic";
/// The width of the number field's text input, in logical pixels.
pub const INPUT_WIDTH: f32 = 48.0;

/// What the page is drawn from.
#[derive(Clone, Debug, PartialEq)]
pub struct Input {
    /// The value each control shows.
    pub values: Settings,
    /// The text being typed into the number field and not yet taken, if
    /// any. The field shows it in place of the value.
    pub typed: Option<String>,
    /// Whether the latest store of a control's setting failed.
    pub notice: bool,
    /// The settings that the engine runs with: those of the last load or
    /// settings watch report. The state line under a provider switch
    /// follows these and not the shown value, so that it changes when the
    /// change is applied, and keeps the applied state after a failed
    /// store.
    pub applied: Settings,
    /// The state of each source of sensors, in the order of
    /// `about::SOURCES`, as the About page shows it.
    pub sources: [Source; 5],
    /// The number of lm-sensors readings of drive chips in the latest
    /// snapshot (see `drive_count`).
    pub drive_count: usize,
    /// The kind of package this program was built for.
    pub package: Package,
    /// The state of the Defaults card's row.
    pub defaults: DefaultsRow,
}

/// The number of readings in `last` that lm-sensors read from a drive's
/// chip, of every class and whether the settings show them or not; 0
/// before the first snapshot. The state line of the switch "lm-sensors
/// (drives only)" shows it, because that switch controls those readings
/// only.
pub fn drive_count(last: Option<&Snapshot>) -> usize {
    last.map_or(0, |s| {
        s.readings
            .iter()
            .filter(|r| {
                r.provider == Provider::LmSensors && r.chip.as_deref().is_some_and(drive_chip)
            })
            .count()
    })
}

/// The control of an item, with what it currently shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// The number field (item 1, the poll interval): its value, the text
    /// it shows (the typed text while there is one, else the value),
    /// whether − and + are enabled, and whether typed text waits to be
    /// taken.
    Number {
        value: u32,
        text: String,
        minus: bool,
        plus: bool,
        typing: bool,
    },
    Switch(bool),
    /// A drop-down list (the two text sizes and the temperature unit):
    /// its entry texts and the index of the selected one.
    List {
        items: Vec<String>,
        shown: usize,
    },
}

/// One row of a section: a label and the control that edits one setting.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// The item's number, which its messages carry (see `LABELS_ITEM`).
    pub number: usize,
    pub label: String,
    pub control: Kind,
    /// The settings key the control stores (one of `puron_config::KEYS`).
    pub key: &'static str,
    /// The tooltip, if the item has one: the ID of its translation
    /// message and the translated text.
    pub tooltip: Option<(&'static str, String)>,
    /// The line under the label that shows the state of the item's
    /// source of sensors. Only the six provider switches, items 11 to 16,
    /// have one. It is part of the item and answers no click.
    pub state: Option<StateLine>,
}

/// The state of a source of sensors under its switch: the text the About
/// page shows for that state ("available" with the count of readings),
/// and its color role.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateLine {
    pub text: String,
    pub role: Role,
}

/// A group of items under a heading. The heading is drawn after a small
/// tile that holds `icon` in the color of `role`.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub heading: String,
    pub icon: &'static str,
    pub role: Role,
    pub items: Vec<Item>,
}

/// One drawn entry of the page, from top to bottom.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    /// The entry that returns to the temperatures: an icon from the COSMIC
    /// theme and the text "Back".
    Back {
        icon: &'static str,
        text: String,
    },
    Separator,
    /// The line shown while the latest store of a setting has failed.
    Notice(String),
    Section(Section),
    Defaults(Defaults),
}

/// The page's entries in the order they are drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub entries: Vec<Entry>,
    /// The space in px at the left and right of the page, always
    /// `popup::PAGE_SIDE_PADDING`.
    pub side_padding: u16,
}

impl Plan {
    /// The sections, in order.
    pub fn sections(&self) -> Vec<&Section> {
        self.entries
            .iter()
            .filter_map(|e| match e {
                Entry::Section(s) => Some(s),
                _ => None,
            })
            .collect()
    }

    /// Every item across the sections; item `n` is at index `n - 1`.
    pub fn items(&self) -> Vec<&Item> {
        self.sections()
            .into_iter()
            .flat_map(|s| s.items.iter())
            .collect()
    }

    /// The notice's text, while the page shows one.
    pub fn notice(&self) -> Option<&str> {
        self.entries.iter().find_map(|e| match e {
            Entry::Notice(t) => Some(t.as_str()),
            _ => None,
        })
    }

    /// The Defaults card.
    pub fn defaults(&self) -> Option<&Defaults> {
        self.entries.iter().find_map(|e| match e {
            Entry::Defaults(d) => Some(d),
            _ => None,
        })
    }
}

/// The new value a switch or a list gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    /// A switch turned on (true) or off.
    Switch(bool),
    /// A list's entry at this index: the panel or dock text size, in the
    /// order of `TextSize::ALL`, or the temperature unit, in the order of
    /// `UNITS`.
    Entry(usize),
}

/// A message of one of the page's controls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    /// The switch or list of item `item` was set to `choice`.
    Change { item: usize, choice: Choice },
    /// The number field's text, as it stands after a keystroke.
    Typed(String),
    /// Enter in the number field.
    Enter,
    /// The number field lost the keyboard focus.
    FocusLost,
    /// The number field's + button.
    Plus,
    /// The number field's − button.
    Minus,
    /// The button "Restore…" of the Defaults card, which asks whether to
    /// restore the defaults.
    RestoreAsked,
    /// The button "Cancel" of that question.
    RestoreCancelled,
    /// The button "Restore" of that question.
    RestoreConfirmed,
}

/// The state of the Defaults card's one row. `app::App` holds it; the
/// page only draws it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DefaultsRow {
    /// The row's text and sub text with the button "Restore…".
    #[default]
    Idle,
    /// The question, with "Cancel" and "Restore", in place of the row.
    Asking,
    /// The text that says the defaults were restored, with "Restore…",
    /// until the page is left.
    Done,
}

/// How a button of the Defaults card is drawn: libcosmic's standard
/// button, or its suggested one in the accent color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonStyle {
    Standard,
    Suggested,
}

/// A button of the Defaults card: its text, its style and its message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Button {
    pub text: String,
    pub style: ButtonStyle,
    pub edit: Edit,
}

/// What the Defaults card's row shows in each state of [`DefaultsRow`].
#[derive(Clone, Debug, PartialEq)]
pub enum RowShown {
    Idle {
        label: String,
        description: String,
        button: Button,
    },
    Asking {
        question: String,
        cancel: Button,
        restore: Button,
    },
    Done {
        text: String,
        role: Role,
        button: Button,
    },
}

/// The Defaults card, the last of the page: a heading with its tile, as
/// the sections have, and one row that restores every setting.
#[derive(Clone, Debug, PartialEq)]
pub struct Defaults {
    pub heading: String,
    pub icon: &'static str,
    pub role: Role,
    pub row: RowShown,
}

/// The widget message of a click or a keystroke on the page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Clicked {
    Back,
    Edit(Edit),
}

/// The number of the item "Show Label on Panel". It came after the other
/// twenty, so it has the next free number, although it is shown third,
/// right after "Show Icon on Panel"; its name on the page is `2a`. The
/// other items keep the numbers they always had.
pub const LABELS_ITEM: usize = 21;

/// The name of item `item` in widget IDs: its number, or `2a` for
/// `LABELS_ITEM`, the item that is shown after item 2.
pub fn item_name(item: usize) -> String {
    if item == LABELS_ITEM {
        "2a".to_string()
    } else {
        item.to_string()
    }
}

/// The item numbers of a section whose first and last item are `first`
/// and `last`, in the order they are shown: `LABELS_ITEM` right after
/// item 2.
fn section_items(first: usize, last: usize) -> Vec<usize> {
    let mut items = Vec::new();
    for item in first..=last {
        items.push(item);
        if item == 2 {
            items.push(LABELS_ITEM);
        }
    }
    items
}

/// The settings key of each item: entry `n - 1` belongs to item `n`.
/// `debug_logging` and `pinned` have no item; the page does not edit
/// them.
pub const KEYS: [&str; 21] = [
    puron_config::POLL_INTERVAL_SECS,
    puron_config::SHOW_PANEL_ICONS,
    puron_config::PANEL_TEXT_SIZE,
    puron_config::DOCK_TEXT_SIZE,
    puron_config::TEMPERATURE_UNIT,
    puron_config::SHOW_TEMPERATURE_UNIT,
    puron_config::SHOW_ROTATION_RATE_UNIT,
    puron_config::SHOW_VOLTAGE_UNIT,
    puron_config::SHOW_POWER_UNIT,
    puron_config::SHOW_DECIMALS,
    puron_config::PROVIDER_LM_SENSORS,
    puron_config::PROVIDER_LIQUIDCTL,
    puron_config::PROVIDER_NVIDIA,
    puron_config::PROVIDER_LM_SENSORS_DRIVES,
    puron_config::PROVIDER_UDISKS2,
    puron_config::PROVIDER_NVME,
    puron_config::SHOW_TEMPERATURE,
    puron_config::SHOW_ROTATION_RATE,
    puron_config::SHOW_VOLTAGE,
    puron_config::SHOW_POWER,
    puron_config::SHOW_PANEL_LABELS,
];

/// The five sections, as the first and last item number of each. `heading`
/// gives their headings in the same order.
const SECTIONS: [(usize, usize); 5] = [(1, 10), (11, 12), (13, 13), (14, 16), (17, 20)];

/// The icon and color role of each section's tile, in the order of
/// `SECTIONS`: a monitor for the display options, a chip for the generic
/// providers, a graphics card, a hard disk, and a thermometer for the
/// shown sensors. Four are icons that Puron already uses for its device
/// kinds; the monitor comes from the COSMIC icon theme. The generic
/// providers take the CPU's color, the accent, as the display options do;
/// their icons tell the two apart.
pub const SECTION_LOOKS: [(&str, Role); 5] = [
    ("video-display-symbolic", Role::Accent),
    ("puron-cpu-temperature-symbolic", Role::Accent),
    ("puron-gpu-temperature-symbolic", Role::Purple),
    ("drive-harddisk-system-symbolic", Role::Indigo),
    ("puron-temperature-symbolic", Role::Green),
];

/// The icon and color role of the Defaults card's tile: a counter-clockwise
/// arrow from the COSMIC icon theme, in the warning color, because its
/// button undoes every choice the user made.
pub const DEFAULTS_LOOK: (&str, Role) = ("document-revert-symbolic", Role::Warning);

/// The Defaults card in the state `row`. "Restore…" asks first; the
/// question's "Restore" is the suggested button, in the accent.
fn defaults_card(row: DefaultsRow) -> Defaults {
    let ask = || Button {
        text: fl!("button-restore-ask"),
        style: ButtonStyle::Standard,
        edit: Edit::RestoreAsked,
    };
    let row = match row {
        DefaultsRow::Idle => RowShown::Idle {
            label: fl!("label-restore-defaults"),
            description: fl!("desc-restore-defaults"),
            button: ask(),
        },
        DefaultsRow::Asking => RowShown::Asking {
            question: fl!("restore-question"),
            cancel: Button {
                text: fl!("button-cancel"),
                style: ButtonStyle::Standard,
                edit: Edit::RestoreCancelled,
            },
            restore: Button {
                text: fl!("button-restore"),
                style: ButtonStyle::Suggested,
                edit: Edit::RestoreConfirmed,
            },
        },
        DefaultsRow::Done => RowShown::Done {
            text: fl!("restore-done"),
            role: Role::Accent,
            button: ask(),
        },
    };
    let (icon, role) = DEFAULTS_LOOK;
    Defaults {
        heading: fl!("section-defaults"),
        icon,
        role,
        row,
    }
}

/// The state line of item `item`, or `None` for an item that is not a
/// provider switch. The first case that holds decides:
///
/// - The switch is off in the applied settings: "off". The drives switch
///   is off too while lm-sensors itself is off, since lm-sensors then
///   reads nothing, drives included.
/// - liquidctl in the Flatpak: "not available in the Flatpak", as on the
///   About page, because the Flatpak cannot run the host's program.
/// - The source is not available: "not available".
/// - The source is available: "available" and its count; for the drives
///   switch the count of drive readings.
/// - The source is off although its switch is on: the snapshot was taken
///   before the source started, or there is none yet. A started source
///   that has not reported is available with no readings, so the line
///   says "available · 0".
fn state_line(item: usize, input: &Input) -> Option<StateLine> {
    let provider = match item {
        11 | 14 => Provider::LmSensors,
        12 => Provider::Liquidctl,
        13 => Provider::Nvidia,
        15 => Provider::Udisks2,
        16 => Provider::NvmeCli,
        _ => return None,
    };
    let mut applied = input.applied.clone();
    let on = *switch(&mut applied, item).expect("a provider switch")
        && (item != 14 || input.applied.provider_lm_sensors);
    let index = about::SOURCES
        .iter()
        .position(|(p, _)| *p == provider)
        .expect("a source of the About page");
    let line = |text: String, role| StateLine { text, role };
    // The count is joined to the entry in code, as on the About page, so
    // the number is never looked up in the catalog.
    let available = |n: usize| line(format!("{} · {n}", fl!("source-available")), Role::Success);
    Some(if !on {
        line(fl!("source-off"), Role::Muted)
    } else if provider == Provider::Liquidctl && input.package == Package::Flatpak {
        line(fl!("source-flatpak"), Role::Warning)
    } else {
        match input.sources[index] {
            Source::NotAvailable => line(fl!("source-unavailable"), Role::Muted),
            Source::Available(_) if item == 14 => available(input.drive_count),
            Source::Available(n) => available(n),
            Source::Off => available(0),
        }
    })
}

/// The translated heading of section `section`, counted from 0.
fn heading(section: usize) -> String {
    match section {
        0 => fl!("heading-display"),
        1 => fl!("heading-generic"),
        2 => fl!("heading-gpu"),
        3 => fl!("heading-drive"),
        _ => fl!("heading-shown"),
    }
}

/// The label of item `item`. Items 11 to 16 switch a sensor source on or
/// off. All of them but item 14 are labelled with the source's product
/// name, which is not translated. Item 14 switches a part of a source,
/// the drives that lm-sensors reads, so its label holds a translated
/// word. The other labels are translated.
fn label(item: usize) -> String {
    match item {
        1 => fl!("label-poll"),
        2 => fl!("label-panel-icons"),
        LABELS_ITEM => fl!("label-panel-labels"),
        3 => fl!("label-panel-text-size"),
        4 => fl!("label-dock-text-size"),
        5 => fl!("label-temp-unit"),
        6 => fl!("label-temp-suffix"),
        7 => fl!("label-fan-suffix"),
        8 => fl!("label-volt-suffix"),
        9 => fl!("label-watt-suffix"),
        10 => fl!("label-decimals"),
        11 => "lm-sensors".to_string(),
        12 => "liquidctl".to_string(),
        13 => "Nvidia".to_string(),
        14 => fl!("label-lm-sensors-drives"),
        15 => "Udisks2".to_string(),
        16 => "nvme-cli".to_string(),
        17 => fl!("class-temperature"),
        18 => fl!("class-rotation"),
        19 => fl!("class-voltage"),
        _ => fl!("class-power"),
    }
}

/// The tooltip of item `item`; only items 3, 4, 10, 11, 12 and 14 have
/// one.
fn tooltip_of(item: usize) -> Option<(&'static str, String)> {
    match item {
        3 => Some(("tip-panel-text-size", fl!("tip-panel-text-size"))),
        4 => Some(("tip-dock-text-size", fl!("tip-dock-text-size"))),
        10 => Some(("tip-decimals", fl!("tip-decimals"))),
        11 => Some(("tip-lm-sensors", fl!("tip-lm-sensors"))),
        12 => Some(("tip-liquidctl", fl!("tip-liquidctl"))),
        14 => Some(("tip-lm-sensors-drives", fl!("tip-lm-sensors-drives"))),
        _ => None,
    }
}

/// The entry texts of a text size list, in the order of `TextSize::ALL`.
/// `TextSize::MatchPanel` has its own text in each list, `match_text`; a
/// fixed size is its number joined to the translated unit, so the number
/// itself is never looked up in the catalog.
fn text_size_items(match_text: String) -> Vec<String> {
    let px = fl!("suffix-px");
    TextSize::ALL
        .iter()
        .map(|t| match t.fixed_px() {
            Some(n) => format!("{n}{px}"),
            None => match_text.clone(),
        })
        .collect()
}

/// The setting in `s` that the text size list of item `item` changes.
/// `None` for any item but 3 and 4.
fn text_size(s: &mut Settings, item: usize) -> Option<&mut TextSize> {
    match item {
        3 => Some(&mut s.panel_text_size),
        4 => Some(&mut s.dock_text_size),
        _ => None,
    }
}

/// The temperature units in the order of the list's entries.
pub const UNITS: [TemperatureUnit; 2] = [TemperatureUnit::Celsius, TemperatureUnit::Fahrenheit];

/// The list's entry texts, in the order of `UNITS`.
fn unit_items() -> Vec<String> {
    vec![fl!("suffix-celsius"), fl!("suffix-fahrenheit")]
}

/// The setting in `s` that the switch of item `item` changes. `None` for
/// an item without a switch (1, 3, 4 and 5) or a number outside 1 to 21.
fn switch(s: &mut Settings, item: usize) -> Option<&mut bool> {
    Some(match item {
        2 => &mut s.show_panel_icons,
        LABELS_ITEM => &mut s.show_panel_labels,
        6 => &mut s.show_temperature_unit,
        7 => &mut s.show_rotation_rate_unit,
        8 => &mut s.show_voltage_unit,
        9 => &mut s.show_power_unit,
        10 => &mut s.show_decimals,
        11 => &mut s.provider_lm_sensors,
        12 => &mut s.provider_liquidctl,
        13 => &mut s.provider_nvidia,
        14 => &mut s.provider_lm_sensors_drives,
        15 => &mut s.provider_udisks2,
        16 => &mut s.provider_nvme,
        17 => &mut s.show_temperature,
        18 => &mut s.show_rotation_rate,
        19 => &mut s.show_voltage,
        20 => &mut s.show_power,
        _ => return None,
    })
}

/// The poll interval, in seconds, that the typed text `text` gives.
///
/// Leading ASCII white space is skipped. The longest prefix that reads as
/// a decimal number is taken: an optional sign, digits with at most one
/// decimal point, and an exponent only if the exponent has a digit. The
/// rest of the text is ignored, and text with no digit at its start reads
/// as 0. The number is then clamped to 1..=60 and its fraction dropped,
/// so "abc" gives 1, "7.9s" gives 7 and "1e3" gives 60.
pub fn read_interval(text: &str) -> u32 {
    let t = text.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let b = t.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let mut digits = 0;
    let mut dot = false;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            digits += 1;
        } else if b[i] == b'.' && !dot {
            dot = true;
        } else {
            break;
        }
        i += 1;
    }
    let number = if digits == 0 {
        0.0
    } else {
        // Take the exponent only if it has at least one digit, so that a
        // trailing "e" or "e+" is ignored.
        let mut j = i;
        if j < b.len() && (b[j] == b'e' || b[j] == b'E') {
            j += 1;
            if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
                j += 1;
            }
            let start = j;
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            if j > start {
                i = j;
            }
        }
        t[..i].parse::<f64>().unwrap_or(0.0)
    };
    number.clamp(POLL_INTERVAL_MIN as f64, POLL_INTERVAL_MAX as f64) as u32
}

/// A setting to store: its key and its new value.
pub type Store = (&'static str, Value);

/// Sets the shown poll interval to `value`, and asks to store it when it
/// differs from the shown one.
fn set_interval(values: &mut Settings, value: u32) -> Vec<Store> {
    if value == values.poll_interval_secs {
        return Vec::new();
    }
    values.poll_interval_secs = value;
    vec![(KEYS[0], Value::U32(value))]
}

/// Takes the typed text, if any: reads it with `read_interval` and asks to
/// store the result when it differs from the shown interval.
fn take_typed(values: &mut Settings, typed: &mut Option<String>) -> Vec<Store> {
    match typed.take() {
        Some(text) => set_interval(values, read_interval(&text)),
        None => Vec::new(),
    }
}

/// Applies one control's message to the shown `values` and the `typed`
/// text, and returns what to store, in order. A switch, a list choice, a
/// button press or taken text asks for a store at once, but only when it
/// changes the shown value; a keystroke changes only the typed text.
pub fn edit(values: &mut Settings, typed: &mut Option<String>, e: Edit) -> Vec<Store> {
    match e {
        Edit::Change {
            item: 5,
            choice: Choice::Entry(index),
        } => {
            let Some(&unit) = UNITS.get(index) else {
                return Vec::new();
            };
            if unit == values.temperature_unit {
                return Vec::new();
            }
            values.temperature_unit = unit;
            vec![(KEYS[4], Value::TemperatureUnit(unit))]
        }
        Edit::Change {
            item,
            choice: Choice::Entry(index),
        } => {
            let Some(&size) = TextSize::ALL.get(index) else {
                return Vec::new();
            };
            let Some(slot) = text_size(values, item) else {
                return Vec::new();
            };
            if *slot == size {
                return Vec::new();
            }
            *slot = size;
            vec![(KEYS[item - 1], Value::TextSize(size))]
        }
        Edit::Change {
            item,
            choice: Choice::Switch(on),
        } => {
            let Some(slot) = switch(values, item) else {
                return Vec::new();
            };
            if *slot == on {
                return Vec::new();
            }
            *slot = on;
            vec![(KEYS[item - 1], Value::Bool(on))]
        }
        // Whether a button acts depends on the shown value, not on any
        // typed text. A press first takes the typed text, then steps the
        // result by one if that stays within 1 to 60.
        Edit::Plus => {
            if values.poll_interval_secs >= POLL_INTERVAL_MAX {
                return Vec::new();
            }
            let mut out = take_typed(values, typed);
            let v = values.poll_interval_secs;
            if v < POLL_INTERVAL_MAX {
                out.extend(set_interval(values, v + 1));
            }
            out
        }
        Edit::Minus => {
            if values.poll_interval_secs <= POLL_INTERVAL_MIN {
                return Vec::new();
            }
            let mut out = take_typed(values, typed);
            let v = values.poll_interval_secs;
            if v > POLL_INTERVAL_MIN {
                out.extend(set_interval(values, v - 1));
            }
            out
        }
        Edit::Typed(text) => {
            *typed = Some(text);
            Vec::new()
        }
        Edit::Enter => take_typed(values, typed),
        // The text input reports its focus loss before a click on "Back"
        // arrives, so a user who empties the field and leaves loses the
        // focus first. The focus loss therefore drops an empty text as
        // leaving does; taking it would store the 1 that it reads as.
        Edit::FocusLost => leave(values, typed),
        // "Restore…" takes a typed interval first, as leaving the page
        // does, so that the value the user typed is not lost when the
        // question is cancelled. The reset itself is `app::App`'s.
        Edit::RestoreAsked => leave(values, typed),
        Edit::RestoreCancelled | Edit::RestoreConfirmed => Vec::new(),
    }
}

/// What a focus loss of the number field stores, and what leaving the
/// page stores, by "Back" or by the popup closing: the typed text is taken
/// as Enter takes it, except that an emptied field stores nothing and
/// shows the stored value again, so that clearing the field does not set
/// the 1 that an empty text reads as.
pub fn leave(values: &mut Settings, typed: &mut Option<String>) -> Vec<Store> {
    if typed.as_deref() == Some("") {
        *typed = None;
    }
    take_typed(values, typed)
}

/// The shown values after the settings watch reported `new`: every control
/// takes the reported value, except the number field while text is being
/// typed into it, so that the text and the value it is compared with stay
/// as the user left them.
pub fn delivered(values: &Settings, typed: &Option<String>, new: &Settings) -> Settings {
    let mut next = new.clone();
    if typed.is_some() {
        next.poll_interval_secs = values.poll_interval_secs;
    }
    next
}

/// The plan of the page for `input`.
pub fn plan(input: &Input) -> Plan {
    let mut shown = input.values.clone();
    let mut entries = vec![
        Entry::Back {
            icon: BACK_ICON,
            text: fl!("about-back"),
        },
        Entry::Separator,
    ];
    if input.notice {
        entries.push(Entry::Notice(fl!("notice-store-failed")));
    }
    for (s, &(first, last)) in SECTIONS.iter().enumerate() {
        let items = section_items(first, last)
            .into_iter()
            .map(|item| {
                let control = match item {
                    1 => {
                        let value = shown.poll_interval_secs;
                        Kind::Number {
                            value,
                            text: input.typed.clone().unwrap_or_else(|| value.to_string()),
                            minus: value > POLL_INTERVAL_MIN,
                            plus: value < POLL_INTERVAL_MAX,
                            typing: input.typed.is_some(),
                        }
                    }
                    3 | 4 => Kind::List {
                        items: text_size_items(if item == 3 {
                            fl!("text-size-match")
                        } else {
                            fl!("text-size-match-dock")
                        }),
                        shown: {
                            let size = *text_size(&mut shown, item).expect("a text size");
                            TextSize::ALL.iter().position(|&t| t == size).unwrap_or(0)
                        },
                    },
                    5 => Kind::List {
                        items: unit_items(),
                        shown: UNITS
                            .iter()
                            .position(|&u| u == shown.temperature_unit)
                            .unwrap_or(0),
                    },
                    _ => Kind::Switch(*switch(&mut shown, item).expect("a switch")),
                };
                Item {
                    number: item,
                    label: label(item),
                    control,
                    key: KEYS[item - 1],
                    tooltip: tooltip_of(item),
                    state: state_line(item, input),
                }
            })
            .collect();
        let (icon, role) = SECTION_LOOKS[s];
        entries.push(Entry::Section(Section {
            heading: heading(s),
            icon,
            role,
            items,
        }));
    }
    entries.push(Entry::Defaults(defaults_card(input.defaults)));
    Plan {
        entries,
        side_padding: PAGE_SIDE_PADDING,
    }
}

/// The answer to a message of the page. Every message leaves the popup
/// open: "Back" returns to the temperatures, and a control's message is
/// sent on so that the event loop stores its change.
pub fn clicked(_plan: &Plan, clicked: Clicked) -> Reply {
    let event = match clicked {
        Clicked::Back => Event::Back,
        Clicked::Edit(e) => Event::Edit(e),
    };
    Reply {
        event: Some(event),
        close: false,
    }
}

/// The widget ID with the name `name`, as the tests look it up.
///
/// `item-<N>` (N is the item number, from 1), `control-<N>`, `section-<N>`,
/// `minus` and `plus` are containers with no padding around the item row,
/// its control, the section and the number field's two buttons, so they
/// add nothing to the layout. `back` is the button "Back", `back-icon` its
/// icon and `back-text` its text, `separator` the line under it, `content`
/// everything below that line, `scroll` is the scroll area, `input` the
/// number field's text input and `notice` the line that reports a failed
/// store. `card-<S>` is the card of section S, and `card-<S>-divider-<K>`
/// the line under its K-th item. The Defaults card is section 6; its row
/// is `item-defaults`, and in it `defaults-label` holds the row's text
/// `defaults-text` over its sub text `defaults-description`,
/// `defaults-ask` is the button "Restore…", `defaults-question` the
/// question, `defaults-cancel` and `defaults-restore` its buttons, and
/// `defaults-done` the text shown after a restore.
pub fn id(name: impl Into<String>) -> Id {
    Id::new(name.into())
}

/// The number field: a − button, a text input and a + button in a row. A
/// button that is not enabled has no press message, so libcosmic draws it
/// disabled. A keystroke only records the text; Enter or leaving the field
/// takes it. libcosmic's text input reports a focus loss at every click
/// outside it, focused or not, so the field asks for that message only
/// while typed text waits to be taken: a click elsewhere on the page then
/// sends nothing but its own message.
fn number<'a>(
    text_shown: &'a str,
    minus: bool,
    plus: bool,
    typing: bool,
) -> cosmic::Element<'a, Clicked> {
    let space = cosmic::theme::spacing().space_xxs;
    let minus = button::icon(icon::from_name(MINUS_ICON))
        .on_press_maybe(minus.then_some(Clicked::Edit(Edit::Minus)));
    let plus = button::icon(icon::from_name(PLUS_ICON))
        .on_press_maybe(plus.then_some(Clicked::Edit(Edit::Plus)));
    let input = text_input("", text_shown)
        .id(id("input"))
        .width(Length::Fixed(INPUT_WIDTH))
        .on_input(|t| Clicked::Edit(Edit::Typed(t)))
        .on_submit(|_| Clicked::Edit(Edit::Enter));
    let input = if typing {
        input.on_unfocus(Clicked::Edit(Edit::FocusLost))
    } else {
        input
    };
    row::with_children(vec![
        container(minus).id(id("minus")).into(),
        input.into(),
        container(plus).id(id("plus")).into(),
    ])
    .spacing(space)
    .align_y(Alignment::Center)
    .into()
}

/// The control of item `n`, wrapped in its `control-<n>` container.
fn control<'a>(n: usize, c: &'a Kind) -> cosmic::Element<'a, Clicked> {
    let widget: cosmic::Element<'a, Clicked> = match c {
        Kind::Number {
            text,
            minus,
            plus,
            typing,
            ..
        } => number(text, *minus, *plus, *typing),
        Kind::Switch(on) => toggler(*on)
            .on_toggle(move |on| {
                Clicked::Edit(Edit::Change {
                    item: n,
                    choice: Choice::Switch(on),
                })
            })
            .into(),
        // The list has no popup of its own: it opens over the page,
        // inside the applet's popup.
        Kind::List { items, shown } => dropdown(items.as_slice(), Some(*shown), move |index| {
            Clicked::Edit(Edit::Change {
                item: n,
                choice: Choice::Entry(index),
            })
        })
        .into(),
    };
    container(widget)
        .id(id(format!("control-{}", item_name(n))))
        .into()
}

/// The padding in px of an item inside its section's card: 6 at the top
/// and bottom and 14 at the sides, tighter than libcosmic's default of 8
/// and 24, so that the labels line up with the texts in the About page's
/// cards.
const ITEM_PADDING: [f32; 2] = [6.0, 14.0];
/// Where the divider between two items starts, in px from the card's left
/// edge: at the labels.
const ITEM_DIVIDER_INSET: f32 = 14.0;

/// Section `s`'s heading (counted from 1): its tile, then its text, as the
/// section headings of the temperatures are drawn. The tile is
/// `tile-<s>`, its icon `tile-icon-<s>` and the text `heading-<s>`.
fn heading_block<'a>(
    s: usize,
    heading: &'a str,
    icon: &'static str,
    role: Role,
) -> cosmic::Element<'a, Clicked> {
    let tile = look::icon_tile(
        icon,
        role,
        id(format!("tile-{s}")),
        id(format!("tile-icon-{s}")),
    );
    row::with_children(vec![
        tile,
        container(text::heading(heading))
            .id(id(format!("heading-{s}")))
            .into(),
    ])
    .spacing(look::TILE_GAP)
    .align_y(Alignment::Center)
    .into()
}

/// Section `s` (counted from 1) from its heading block and its card, in
/// the layout of libcosmic's settings section, the heading 8 px above the
/// card. It is built here so that the card has an ID of its own, `card-<s>`;
/// the section is `section-<s>`.
fn section<'a>(
    s: usize,
    heading: cosmic::Element<'a, Clicked>,
    card: container::Container<'a, Clicked, cosmic::Theme, cosmic::Renderer>,
) -> cosmic::Element<'a, Clicked> {
    let section: cosmic::Element<'a, Clicked> = column::with_capacity(2)
        .spacing(8)
        .push(heading)
        .push(container(card).id(id(format!("card-{s}"))))
        .into();
    container(section).id(id(format!("section-{s}"))).into()
}

/// The space in px between the question of the Defaults card and its
/// buttons, and between the two buttons. It is fixed, unlike the theme's
/// spacing, which changes with the desktop's density.
const QUESTION_GAP: f32 = 8.0;

/// A button of the Defaults card, in a container with the ID `name`.
fn defaults_button<'a>(b: &'a Button, name: &str) -> cosmic::Element<'a, Clicked> {
    let widget = match b.style {
        ButtonStyle::Standard => button::standard(b.text.as_str()),
        ButtonStyle::Suggested => button::suggested(b.text.as_str()),
    };
    container(widget.on_press(Clicked::Edit(b.edit.clone())))
        .id(id(name))
        .into()
}

/// The Defaults card's row as `row` shows it.
///
/// Idle is laid out as libcosmic's settings item with a description: the
/// label in body text over the smaller sub text, 2 px apart, in a block
/// that fills the room beside the button. It is built here, not with
/// `settings::item::builder`, so that the label and the sub text have IDs.
/// Asking replaces the row with the question over the two buttons at its
/// right end. Done puts the done text, in the accent, in place of the
/// label and the sub text. Every text wraps, so the row is never wider
/// than the page.
fn defaults_row<'a>(row: &'a RowShown) -> cosmic::Element<'a, Clicked> {
    let content: cosmic::Element<'a, Clicked> = match row {
        RowShown::Idle {
            label,
            description,
            button,
        } => {
            let block = column::with_capacity(2)
                .spacing(2)
                .push(
                    container(text::body(label.as_str()).wrapping(Wrapping::Word))
                        .id(id("defaults-text")),
                )
                .push(
                    container(text::caption(description.as_str()).wrapping(Wrapping::Word))
                        .id(id("defaults-description")),
                )
                .width(Length::Fill);
            settings::item_row(vec![
                container(block)
                    .id(id("defaults-label"))
                    .width(Length::Fill)
                    .into(),
                defaults_button(button, "defaults-ask"),
            ])
            .into()
        }
        RowShown::Asking {
            question,
            cancel,
            restore,
        } => {
            let buttons = row::with_children(vec![
                defaults_button(cancel, "defaults-cancel"),
                defaults_button(restore, "defaults-restore"),
            ])
            .spacing(QUESTION_GAP);
            column::with_capacity(2)
                .spacing(QUESTION_GAP)
                .push(
                    container(
                        text::body(question.as_str())
                            .wrapping(Wrapping::Word)
                            .width(Length::Fill),
                    )
                    .id(id("defaults-question"))
                    .width(Length::Fill),
                )
                .push(
                    container(buttons)
                        .width(Length::Fill)
                        .align_x(Alignment::End),
                )
                .width(Length::Fill)
                .into()
        }
        RowShown::Done { text, role, button } => settings::item_row(vec![
            container(look::styled(text.clone(), TextStyle::Body, *role))
                .id(id("defaults-done"))
                .width(Length::Fill)
                .into(),
            defaults_button(button, "defaults-ask"),
        ])
        .into(),
    };
    container(content)
        .id(id("item-defaults"))
        .width(Length::Fill)
        .into()
}

/// Item `n`'s label with its state line under it, 2 px apart: a dot and,
/// 6 px after it, the state text, both in the state's color. The block is
/// `label-<n>`, the state line `state-<n>` and the dot `dot-<n>`.
///
/// The block fills the room that its row leaves beside the control, as
/// libcosmic's own label does, so the row lays out the control first and a
/// long label or state text wraps instead of squeezing the switch.
fn label_block<'a>(n: usize, label: &'a str, state: &StateLine) -> cosmic::Element<'a, Clicked> {
    let role = state.role;
    let line = row::with_children(vec![
        look::state_dot(role, id(format!("dot-{n}"))),
        look::styled(state.text.clone(), TextStyle::Caption, role),
    ])
    .spacing(look::DOT_GAP)
    .align_y(Alignment::Center);
    container(
        column::with_children(vec![
            text(label).wrapping(Wrapping::Word).into(),
            container(line).id(id(format!("state-{n}"))).into(),
        ])
        .spacing(2),
    )
    .id(id(format!("label-{n}")))
    .width(Length::Fill)
    .into()
}

/// The page's content, drawn from `plan`: "Back", a small rounded button
/// at the left, and the separator, as wide as the popup like the
/// temperatures' entries, then the notice and the sections in one column
/// between the two side paddings, all inside one scroll area so that
/// "Back" scrolls with the page. Each section is its heading block above
/// a card that holds its items, each a settings item row, with a thin
/// divider between two items that starts at the labels; a label too long
/// for its row wraps. libcosmic's switches already take the theme's accent
/// color when on.
pub fn view<'a>(plan: &'a Plan) -> cosmic::Element<'a, Clicked> {
    let mut s = 0;
    let mut children: Vec<cosmic::Element<'a, Clicked>> = Vec::new();
    let mut below: Vec<cosmic::Element<'a, Clicked>> = Vec::new();
    let mut sections: Vec<cosmic::Element<'a, Clicked>> = Vec::new();
    for e in &plan.entries {
        match e {
            Entry::Back {
                icon: name,
                text: t,
            } => {
                let parts = row::with_children(vec![
                    container(icon::from_name(*name).size(16).symbolic(true).icon())
                        .id(id("back-icon"))
                        .into(),
                    container(text::body(t.as_str())).id(id("back-text")).into(),
                ])
                .spacing(8)
                .align_y(Alignment::Center);
                let back = look::back_button(parts).on_press(Clicked::Back);
                children.push(padded(container(back).id(id("back"))).into());
            }
            Entry::Separator => children.push(
                container(padded(divider::horizontal::default()))
                    .id(id("separator"))
                    .width(Length::Fill)
                    .into(),
            ),
            Entry::Notice(t) => below.push(
                container(text(t.as_str()).width(Length::Fill))
                    .id(id("notice"))
                    .width(Length::Fill)
                    .into(),
            ),
            Entry::Section(sec) => {
                s += 1;
                let items = sec.items.iter().map(|it| {
                    // The item's own number, not its place: "Show Label on
                    // Panel" is shown third but keeps its own number, so
                    // that every other item keeps its messages and IDs.
                    let n = it.number;
                    let row = match &it.state {
                        None => settings::item::builder(it.label.as_str())
                            .control(control(n, &it.control)),
                        Some(state) => settings::item_row(vec![
                            label_block(n, &it.label, state),
                            control(n, &it.control),
                        ]),
                    };
                    let item: cosmic::Element<'a, Clicked> = container(row)
                        .id(id(format!("item-{}", item_name(n))))
                        .into();
                    match &it.tooltip {
                        // The tooltip covers the whole item row, at
                        // libcosmic's default position.
                        Some((_, tip)) => {
                            tooltip(item, text(tip.as_str()), tooltip::Position::default()).into()
                        }
                        None => item,
                    }
                });
                let rows = items
                    .map(|item| {
                        look::card_row(item)
                            .padding(ITEM_PADDING)
                            .width(Length::Fill)
                            .into()
                    })
                    .collect();
                let card =
                    look::divided_card(rows, ITEM_DIVIDER_INSET, &format!("card-{s}"), 0.0, 0.0);
                let heading = heading_block(s, &sec.heading, sec.icon, sec.role);
                sections.push(section(s, heading, card));
            }
            Entry::Defaults(d) => {
                s += 1;
                let row = look::card_row(defaults_row(&d.row))
                    .padding(ITEM_PADDING)
                    .width(Length::Fill)
                    .into();
                let card = look::divided_card(
                    vec![row],
                    ITEM_DIVIDER_INSET,
                    &format!("card-{s}"),
                    0.0,
                    0.0,
                );
                let heading = heading_block(s, &d.heading, d.icon, d.role);
                sections.push(section(s, heading, card));
            }
        }
    }
    below.push(settings::view_column(sections).into());
    let space = cosmic::theme::spacing().space_m;
    children.push(
        container(column::with_children(below).spacing(space))
            .id(id("content"))
            .padding(look::content_padding())
            .width(Length::Fill)
            .into(),
    );
    scrollable(column::with_children(children).width(Length::Fill))
        .id(id("scroll"))
        .width(Length::Fill)
        .into()
}
