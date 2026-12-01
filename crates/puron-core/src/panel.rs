//! What the panel shows: one item per pin of a shown class, or a single
//! icon when there is none. This module builds the items and draws
//! nothing. Its state (`State`) is returned to the caller, who passes it
//! back on the next call: the icon memory, and the box memory that keeps
//! the panel from changing width each time a value gets shorter.
//!
//! A pin's *box* is the room its value text takes on the panel. The box is
//! as wide as the widest of the value and the pin's *box text*: a text of
//! the form of the pin's values, written with the digit 8 (the widest
//! digit in common interface fonts), such as `8888 rpm` for a fan. The
//! box text has at least the usual number of digits of its class and
//! grows when a value needs more, so a value that gets shorter leaves its
//! box as wide as before, and the pins after it do not move.

use std::collections::BTreeMap;

use crate::format::{format, Text, TEMPERATURE_DIGITS, VOLTAGE_POWER_DIGITS};
use crate::menu::{chip_kind, icon_kind, Heading, IconKind, LineWord, Shown, ShownLine};
use crate::rows::{
    class_of_identity, Class, Provider, GPU_WORDS, IDENTITY_SEPARATOR, MAXIMUM_WORD,
};
use crate::settings::{Settings, TemperatureUnit};

/// The padding in pixels on each side of an item's value text when panel
/// icons are shown.
pub const PADDING_WITH_ICONS: u32 = 0;
/// The same padding when panel icons are switched off.
pub const PADDING_WITHOUT_ICONS: u32 = 4;

/// The icon next to a pinned reading in the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    /// Panel icons are switched off (`Settings::show_panel_icons`).
    None,
    /// The icon of the reading's class and, for a temperature, of the
    /// kind of its device.
    Kind(IconKind),
    /// Icons are on, but the pin's line has not been found since icons
    /// were switched on or the state was created, so its kind is unknown.
    EmptySlot,
}

/// One panel item: a pin, or the empty state when no pin is of a shown
/// class.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    /// `value` is `None` when the pin has no line in the popup (the panel
    /// shows "⚠"), and `Some(None)` when its line has no value.
    Pin {
        icon: Icon,
        value: Option<Option<Text>>,
    },
    /// Shown alone when there is no item to show: an icon and no value.
    EmptyState,
}

/// What `panel` remembers between calls. `State::default()` is the state
/// at start-up: nothing remembered, so every box starts at the usual
/// width of its class.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// The icon memory: the icon kind last found for each pin, so that a
    /// pin whose line disappears keeps its icon.
    pub icons: BTreeMap<String, IconKind>,
    /// The box memory: for each pin item, the number of digits before the
    /// point of its box text. It only grows while the pin stays on the
    /// panel, so a box never gets narrower.
    pub boxes: BTreeMap<String, usize>,
    /// The settings that the box memory was built under; `None` at
    /// start-up.
    pub box_keys: Option<BoxKeys>,
    /// The kind label memory: what was last found for each pin to build
    /// its kind label and its hover text, so that a pin whose line
    /// disappears keeps both.
    pub kind_labels: BTreeMap<String, LabelData>,
}

/// The short name of a kind of device that a pinned temperature shows on
/// the panel, between its icon and its value, such as "CPU". The panel
/// writes it; the words that need a translation are its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelKind {
    Cpu,
    Gpu,
    /// A drive read through its NVMe controller.
    Nvme,
    /// Any other drive.
    Drive,
    Wifi,
    /// A wired network card.
    Lan,
    /// A memory module.
    Ram,
}

/// The maker of a GPU, as its driver tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vendor {
    Amd,
    Nvidia,
}

/// Something that can tell apart two pins whose kind labels would read
/// the same. The variants are in the order in which they are tried.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fact {
    /// The number of the CPU package that the line reads, shown as `P0`.
    Socket(u64),
    /// The line is its device's Maximum line.
    Maximum,
    Vendor(Vendor),
    /// The size at the end of a drive's name, as written there (`1TB`).
    Size(String),
    /// The number of one CPU core, as its kernel label writes it.
    Core(String),
}

impl Fact {
    /// Whether the fact names the device rather than the line. Such a
    /// fact is only used when another pin has a fact of its sort too, so
    /// that a CPU's package line beside its Maximum line reads "CPU", not
    /// "CPU P0".
    fn names_device(&self) -> bool {
        matches!(self, Fact::Socket(_) | Fact::Vendor(_) | Fact::Size(_))
    }

    fn same_sort(&self, other: &Fact) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

/// The kind label of one panel item: its kind and at most one fact.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KindLabel {
    pub kind: LabelKind,
    pub fact: Option<Fact>,
}

/// The parts of a pin's hover text: the popup's heading of its device
/// (`None` for a fan, voltage or power line, which has none) and the
/// popup's name and word of its line, without the default mark.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hover {
    pub heading: Option<Heading>,
    pub name: String,
    pub word: Option<LineWord>,
}

/// What a pin's kind label and hover text are built from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LabelData {
    /// `None` for a pin that shows no kind label: a fan, a voltage, a
    /// power, or a temperature of a device that Puron does not tell
    /// apart.
    pub kind: Option<LabelKind>,
    /// Every fact the pin has, in the order of `Fact`.
    pub facts: Vec<Fact>,
    pub hover: Option<Hover>,
}

/// The settings whose change empties the box memory: only the temperature
/// unit, the one setting that changes how many digits a value has (45°C
/// is 113°F), so a box grown in one unit would stay too wide in the
/// other. Every other setting keeps the memory, the decimals, the unit
/// switches and the text sizes among them, so that a change of one of
/// them does not make the panel jump: each box keeps its digits and takes
/// the form and size of the new settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoxKeys {
    pub temperature_unit: TemperatureUnit,
}

impl BoxKeys {
    /// The box keys of `settings`.
    pub fn of(settings: &Settings) -> BoxKeys {
        BoxKeys {
            temperature_unit: settings.temperature_unit,
        }
    }
}

/// What `panel` returns: the items, the padding of the value text, and the
/// state to pass back on the next call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Panel {
    pub items: Vec<Item>,
    /// Padding in px on each side of the value text.
    pub padding: u32,
    pub state: State,
    /// The box text of each item, at the item's index in `items`. It is
    /// `None` for the empty-state item and for a pin whose entry names no
    /// class, such as a text that is no identity: no usual width is known
    /// for it, so its box is as wide as its widest text alone.
    pub boxes: Vec<Option<Text>>,
    /// Whether the panel shows kind labels (`Settings::show_panel_labels`).
    pub kind_labels_on: bool,
    /// The kind label of each item, at the item's index in `items`; all
    /// `None` while kind labels are off.
    pub kind_labels: Vec<Option<KindLabel>>,
    /// The number, from 1, that the panel adds to each item whose kind
    /// label reads the same as another item's; all `None` while kind
    /// labels are off.
    pub indexes: Vec<Option<usize>>,
    /// The hover text of each item, whether kind labels are on or off.
    /// `None` for the empty-state item and for a pin whose line has not
    /// been found since the state was created.
    pub hovers: Vec<Option<Hover>>,
}

/// The panel for the pinned list `pinned`, given the popup's lines `shown`
/// and the state that the previous call returned.
pub fn panel(shown: &Shown, pinned: &[String], settings: &Settings, state: &State) -> Panel {
    let s = settings;
    let icons_on = s.show_panel_icons;
    // Remember the icon kind of each pin whose line is found now. With
    // icons off, the memory is cleared and nothing is remembered.
    let mut icons = if icons_on {
        state.icons.clone()
    } else {
        BTreeMap::new()
    };
    if icons_on {
        for id in pinned {
            if let Some((kind, _)) = found(shown, id, s) {
                icons.insert(id.clone(), kind);
            }
        }
    }
    // Forget the icons of entries that are no longer pinned.
    icons.retain(|id, _| pinned.contains(id));
    // One item per pin of a shown class, in popup order; pins with no
    // line in the popup follow, in pinned-list order.
    let mut visible: Vec<&String> = pinned.iter().filter(|id| !hidden(id, s)).collect();
    visible.sort_by_key(|id| shown.place(id).unwrap_or(usize::MAX));
    let mut items: Vec<Item> = visible
        .into_iter()
        .map(|id| {
            let icon = if !icons_on {
                Icon::None
            } else {
                icons.get(id).map_or(Icon::EmptySlot, |k| Icon::Kind(*k))
            };
            // `None` whenever `shown` has no line for the pin, whatever the
            // reason.
            let value = found(shown, id, s).map(|(_, v)| v);
            Item::Pin { icon, value }
        })
        .collect();
    if items.is_empty() {
        // Nothing is pinned, or every pin is of a hidden class.
        items.push(Item::EmptyState);
    }
    let padding = if icons_on {
        PADDING_WITH_ICONS
    } else {
        PADDING_WITHOUT_ICONS
    };
    Panel {
        items,
        padding,
        state: State {
            icons,
            ..State::default()
        },
        boxes: Vec::new(),
        kind_labels_on: s.show_panel_labels,
        kind_labels: Vec::new(),
        indexes: Vec::new(),
        hovers: Vec::new(),
    }
    .with_boxes(shown, pinned, s, state)
    .with_kind_labels(shown, pinned, s, state)
}

/// The digits before the point that a box of `class` starts with: as many
/// as a value of the class usually has, so that the box does not grow in
/// normal use.
fn start_digits(class: Class) -> usize {
    match class {
        Class::Fan => 4,
        Class::Temperature => 3,
        Class::Voltage => 2,
        Class::Power => 3,
    }
}

/// The number of digits before the point of a pin's value: the ASCII
/// digits of its number up to the first `.`. A sign is not a digit. A pin
/// with no line, or whose line has no value, has none.
fn value_digits(value: &Option<Option<Text>>) -> usize {
    match value {
        Some(Some(t)) => t
            .number
            .split('.')
            .next()
            .map_or(0, |whole| whole.bytes().filter(u8::is_ascii_digit).count()),
        _ => 0,
    }
}

/// The box text of a pin of `class` whose box has `digits` digits before
/// the point: the form that `format` gives a value of the class under
/// `settings`, with every digit an 8. A voltage or power carries its sign,
/// and the number of decimals is that of `format`.
fn box_text(class: Class, digits: usize, settings: &Settings) -> Text {
    let whole = "8".repeat(digits);
    let after = match class {
        Class::Fan => 0,
        Class::Temperature => TEMPERATURE_DIGITS[usize::from(settings.show_decimals)],
        Class::Voltage | Class::Power => VOLTAGE_POWER_DIGITS,
    };
    let sign = match class {
        Class::Voltage | Class::Power => "+",
        Class::Fan | Class::Temperature => "",
    };
    let number = if after == 0 {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{}", "8".repeat(after))
    };
    // The unit, or none when the settings hide it, is the one that
    // `format` gives every value of the class, so a box text and the
    // values in its box always agree.
    let unit = format(class, Some(0.0), settings).and_then(|t| t.unit);
    Text { number, unit }
}

/// The pinned entries that give an item, in the order of the items:
/// those that the settings do not hide, in popup order, then those with
/// no line in the popup, in pinned-list order. This is the order in which
/// `panel` builds its items.
fn item_identities<'a>(
    shown: &Shown,
    pinned: &'a [String],
    settings: &Settings,
) -> Vec<&'a String> {
    let mut ids: Vec<&String> = pinned.iter().filter(|id| !hidden(id, settings)).collect();
    ids.sort_by_key(|id| shown.place(id).unwrap_or(usize::MAX));
    ids
}

impl Panel {
    /// Adds the box texts to a panel whose items are built, and the box
    /// memory to its state, from the box memory of `old`, the state that
    /// the previous call returned.
    fn with_boxes(
        mut self,
        shown: &Shown,
        pinned: &[String],
        settings: &Settings,
        old: &State,
    ) -> Panel {
        let keys = BoxKeys::of(settings);
        // A changed temperature unit starts every box again. The state at
        // start-up has no keys and nothing to empty.
        let memory = if old.box_keys.as_ref().is_some_and(|k| *k != keys) {
            BTreeMap::new()
        } else {
            old.boxes.clone()
        };
        let ids = item_identities(shown, pinned, settings);
        // Only the pins that give an item keep an entry: a pin that is
        // unpinned or hidden starts again at its class's usual width when
        // it comes back. A pin whose line is missing still gives an item,
        // so it keeps its box.
        let mut kept = BTreeMap::new();
        let mut boxes = Vec::with_capacity(self.items.len());
        for (i, item) in self.items.iter().enumerate() {
            let text = match (item, ids.get(i)) {
                (Item::Pin { value, .. }, Some(id)) => class_of_identity(id).map(|class| {
                    let digits = memory
                        .get(*id)
                        .copied()
                        .unwrap_or(0)
                        .max(start_digits(class))
                        .max(value_digits(value));
                    kept.insert((*id).clone(), digits);
                    box_text(class, digits, settings)
                }),
                _ => None,
            };
            boxes.push(text);
        }
        self.boxes = boxes;
        self.state.boxes = kept;
        self.state.box_keys = Some(keys);
        self
    }

    /// Adds the kind labels, the indexes and the hover texts to a panel
    /// whose items are built, and the kind label memory to its state, from
    /// the memory of `old`, the state that the previous call returned.
    fn with_kind_labels(
        mut self,
        shown: &Shown,
        pinned: &[String],
        settings: &Settings,
        old: &State,
    ) -> Panel {
        // Each pin whose line is found now takes that line's data; the
        // others keep what was last found for them. Neither panel switch
        // empties the memory, so a pin that goes missing keeps its label
        // and its hover text while labels or icons are off.
        let mut memory = old.kind_labels.clone();
        for id in pinned {
            if let Some(line) = shown.line(id) {
                memory.insert(id.clone(), line_data(shown, line));
            }
        }
        memory.retain(|id, _| pinned.contains(id));
        let ids = item_identities(shown, pinned, settings);
        // A pin never found has no memory entry: its kind and the facts
        // that need no reading come from its identity, so its label shows
        // from start-up, and it has no hover text.
        let data: Vec<Option<LabelData>> = self
            .items
            .iter()
            .enumerate()
            .map(|(i, item)| match (item, ids.get(i)) {
                (Item::Pin { .. }, Some(id)) => Some(
                    memory
                        .get(*id)
                        .cloned()
                        .unwrap_or_else(|| identity_data(id)),
                ),
                _ => None,
            })
            .collect();
        let labels = choose_facts(&data);
        let indexes = number_equal_labels(&labels);
        self.hovers = data
            .iter()
            .map(|d| d.as_ref().and_then(|d| d.hover.clone()))
            .collect();
        if settings.show_panel_labels {
            self.kind_labels = labels;
            self.indexes = indexes;
        } else {
            self.kind_labels = vec![None; data.len()];
            self.indexes = vec![None; data.len()];
        }
        self.state.kind_labels = memory;
        self
    }
}

/// The label data of a found line: its kind label kind, its facts and its
/// hover text.
fn line_data(shown: &Shown, line: &ShownLine) -> LabelData {
    // `Shown::line` gives the first line of an identity in popup order,
    // and the devices come first, so the first device that holds the
    // identity is the device of that line.
    let heading = shown
        .devices
        .iter()
        .find(|d| d.lines.iter().any(|l| l.identity == line.identity))
        .map(|d| d.heading.clone());
    let kind = match line.kind {
        IconKind::CpuTemperature => Some(LabelKind::Cpu),
        IconKind::GpuTemperature => Some(LabelKind::Gpu),
        IconKind::DriveTemperature if read_through_nvme(&line.identity) => Some(LabelKind::Nvme),
        IconKind::DriveTemperature => Some(LabelKind::Drive),
        IconKind::WifiTemperature => Some(LabelKind::Wifi),
        IconKind::WiredNetworkTemperature => Some(LabelKind::Lan),
        IconKind::MemoryTemperature => Some(LabelKind::Ram),
        IconKind::GeneralTemperature | IconKind::Fan | IconKind::Voltage | IconKind::Power => None,
    };
    let size = match &heading {
        Some(Heading::Name(name)) => drive_size(name),
        _ => None,
    };
    let facts = [
        line.facts.package.map(Fact::Socket),
        line.is_maximum().then_some(Fact::Maximum),
        vendor(&line.identity).map(Fact::Vendor),
        size.map(Fact::Size),
        line.facts.core.clone().map(Fact::Core),
    ];
    LabelData {
        kind,
        facts: facts.into_iter().flatten().collect(),
        hover: Some(Hover {
            heading,
            name: line.name.clone(),
            word: line.word,
        }),
    }
}

/// The label data of a pin never found, from its identity alone: the
/// kind of its device as far as the identity tells it, the Maximum fact
/// and the vendor. The socket, the size and the core come only from the
/// readings. A board controller's CPU reading is known as the CPU's only
/// by its kernel label, so it has no kind until it is found.
fn identity_data(id: &str) -> LabelData {
    let maximum = id
        .strip_prefix(MAXIMUM_WORD)
        .is_some_and(|rest| rest.starts_with(IDENTITY_SEPARATOR));
    let facts = [
        maximum.then_some(Fact::Maximum),
        vendor(id).map(Fact::Vendor),
    ];
    LabelData {
        kind: identity_kind(id),
        facts: facts.into_iter().flatten().collect(),
        hover: None,
    }
}

/// The provider word and the device part of a temperature's identity:
/// for lm-sensors the chip name, for another provider the rest of the
/// identity. `None` for an identity of another class, for the CPU group's
/// Maximum line and for a text that is no identity.
fn source(id: &str) -> Option<(&str, &str)> {
    let mut parts = id.splitn(3, IDENTITY_SEPARATOR);
    let first = parts.next()?;
    let provider = parts.next()?;
    let rest = parts.next()?;
    if first != Class::Temperature.word() && first != MAXIMUM_WORD {
        return None;
    }
    // An lm-sensors key is `<chip>/<file>`, and a chip name holds no `/`.
    let device = if provider == Provider::LmSensors.word() {
        rest.split(IDENTITY_SEPARATOR).next().unwrap_or(rest)
    } else {
        rest
    };
    Some((provider, device))
}

/// Whether a drive's identity is read through its NVMe controller: from
/// nvme-cli, or from an lm-sensors chip whose name holds `nvme`.
fn read_through_nvme(id: &str) -> bool {
    match source(id) {
        Some((provider, _)) if provider == Provider::NvmeCli.word() => true,
        Some((provider, chip)) => provider == Provider::LmSensors.word() && chip.contains("nvme"),
        None => false,
    }
}

/// The label kind of a pin from its identity alone, by the same names
/// that give a line its icon.
fn identity_kind(id: &str) -> Option<LabelKind> {
    if id == [MAXIMUM_WORD, "cpu"].join(IDENTITY_SEPARATOR) {
        return Some(LabelKind::Cpu);
    }
    let (provider, device) = source(id)?;
    if provider == Provider::Nvidia.word() {
        return Some(LabelKind::Gpu);
    }
    if provider == Provider::NvmeCli.word() {
        return Some(LabelKind::Nvme);
    }
    if provider == Provider::Udisks2.word() {
        return Some(LabelKind::Drive);
    }
    if provider != Provider::LmSensors.word() {
        return None;
    }
    let chip = device;
    let prefix = chip.split('-').next().unwrap_or(chip);
    if matches!(prefix, "coretemp" | "k10temp" | "zenpower") {
        Some(LabelKind::Cpu)
    } else if GPU_WORDS.iter().any(|w| chip.contains(w)) {
        Some(LabelKind::Gpu)
    } else if chip.contains("nvme") {
        Some(LabelKind::Nvme)
    } else if chip.contains("drivetemp") {
        Some(LabelKind::Drive)
    } else {
        match chip_kind(chip) {
            IconKind::WifiTemperature => Some(LabelKind::Wifi),
            IconKind::WiredNetworkTemperature => Some(LabelKind::Lan),
            IconKind::MemoryTemperature => Some(LabelKind::Ram),
            _ => None,
        }
    }
}

/// The GPU maker that an identity names: AMD for an lm-sensors chip of
/// the `amdgpu` or `radeon` driver, NVIDIA for one of `nouveau` and for
/// the NVIDIA provider.
fn vendor(id: &str) -> Option<Vendor> {
    let (provider, device) = source(id)?;
    if provider == Provider::Nvidia.word() {
        return Some(Vendor::Nvidia);
    }
    if provider != Provider::LmSensors.word() {
        return None;
    }
    if device.contains("amdgpu") || device.contains("radeon") {
        Some(Vendor::Amd)
    } else if device.contains("nouveau") {
        Some(Vendor::Nvidia)
    } else {
        None
    }
}

/// The size at the end of a device heading, such as `1TB` in `Example SSD
/// 100 PRO 1TB`: the last word, when it is digits, optionally a point and
/// more digits, then `GB` or `TB` in any case. It is kept as written.
fn drive_size(heading: &str) -> Option<String> {
    let word = heading.rsplit(' ').next()?;
    let (number, unit) = word.split_at_checked(word.len().checked_sub(2)?)?;
    if !(unit.eq_ignore_ascii_case("GB") || unit.eq_ignore_ascii_case("TB")) {
        return None;
    }
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let ok = match number.split_once('.') {
        Some((whole, part)) => digits(whole) && digits(part),
        None => digits(number),
    };
    ok.then(|| word.to_string())
}

/// The kind label of each item from its label data. An item that shares
/// its kind with another item takes the first of its facts that no other
/// item of that kind has with the same value; a fact that names the device
/// only when another item of that kind has a fact of the same sort. An
/// item alone of its kind takes no fact.
fn choose_facts(data: &[Option<LabelData>]) -> Vec<Option<KindLabel>> {
    data.iter()
        .enumerate()
        .map(|(i, d)| {
            let d = d.as_ref()?;
            let kind = d.kind?;
            let others: Vec<&LabelData> = data
                .iter()
                .enumerate()
                .filter(|&(j, _)| j != i)
                .filter_map(|(_, o)| o.as_ref())
                .filter(|o| o.kind == Some(kind))
                .collect();
            let tells_apart = |f: &&Fact| {
                let taken = others.iter().any(|o| o.facts.contains(f));
                let sort_shared = others
                    .iter()
                    .any(|o| o.facts.iter().any(|g| g.same_sort(f)));
                !taken && (!f.names_device() || sort_shared)
            };
            let fact = if others.is_empty() {
                None
            } else {
                d.facts.iter().find(tells_apart).cloned()
            };
            Some(KindLabel { kind, fact })
        })
        .collect()
}

/// The index of each item whose kind label equals another item's: its
/// place, from 1, among the items with that label, in item order. Every
/// other item has none.
fn number_equal_labels(labels: &[Option<KindLabel>]) -> Vec<Option<usize>> {
    labels
        .iter()
        .enumerate()
        .map(|(i, label)| {
            let label = label.as_ref()?;
            let equal: Vec<usize> = labels
                .iter()
                .enumerate()
                .filter(|(_, other)| other.as_ref() == Some(label))
                .map(|(j, _)| j)
                .collect();
            let place = equal.iter().position(|&j| j == i)?;
            (equal.len() >= 2).then_some(place + 1)
        })
        .collect()
}

/// The icon kind and value text of the line of `id`, or `None` when
/// `shown` has no such line.
fn found(shown: &Shown, id: &str, settings: &Settings) -> Option<(IconKind, Option<Text>)> {
    let line = shown.line(id)?;
    // The line's value goes through `format`, as in the menu.
    Some((icon_kind(line), format(line.class, line.value, settings)))
}

/// Whether the settings hide the line of pin `id`: its class is switched
/// off (`show_temperature`, `show_rotation_rate`, `show_voltage`,
/// `show_power`), or it is a line of a drive while lm-sensors does not
/// read drives (`provider_lm_sensors_drives`). Such a pin has no item on
/// the panel.
fn hidden(id: &str, settings: &Settings) -> bool {
    settings.shown_classes().hides(id)
}
