//! The panel button's content: a `Plan` built from the items that
//! `puron_core::panel::panel` chose, and the widgets drawn from it. This
//! module chooses no item, value or icon kind itself and holds no state.
//! It also owns the map from icon kinds to icon names, which the popup
//! uses too.
//!
//! Each value text sits in a *box*: room as wide as the widest of the
//! value and the item's box texts (see `puron_core::panel`), with the
//! value at its right edge, or at its left edge when kind labels are
//! shown. A value that gets shorter then leaves the box, and every
//! element after it, where they were.
//!
//! A *kind label* is the short name of a pinned temperature's kind of
//! device, such as "CPU" or "NVMe 1TB", drawn between the item's icon and
//! its value when `Settings::show_panel_labels` is on; `puron_core::panel`
//! decides it. It is not the *label padding*, the room left and right of
//! each value box when icons are off (`Plan::padding`).

use cosmic::applet::{Context, PanelType};
use cosmic::iced::advanced::layout::{Layout, Limits, Node};
use cosmic::iced::advanced::widget::{Tree, Widget};
use cosmic::iced::advanced::{mouse, renderer};
use cosmic::iced::alignment::{Horizontal, Vertical};
use cosmic::iced::widget::text::{LineHeight, Wrapping};
use cosmic::iced::widget::Stack;
use cosmic::iced::{Alignment, Background, Border, Length, Padding, Rectangle, Size};
use cosmic::widget::{button, column, container, icon, row, text, Id, Space};
use puron_core::menu::{Heading, IconKind, LineWord, Section};
use puron_core::panel::{Fact, Hover, Icon, Item, KindLabel, LabelKind, Panel, Vendor};
use puron_core::rows::{self as core_rows, NAME_LIMIT};
use puron_core::settings::Settings;

use crate::i18n;

/// The space between neighbouring elements, in px, in both orientations.
/// It is zero: the icon padding and the label padding alone separate them.
pub const SPACING: f32 = 0.0;

/// The padding in px before and after every icon, along a horizontal
/// panel.
pub const ICON_PADDING_HORIZONTAL: f32 = 9.0;

/// The padding in px above and below every icon, along a vertical panel.
pub const ICON_PADDING_VERTICAL: f32 = 5.0;

/// With kind labels shown on a horizontal panel, the room in px after a
/// pin's icon, up to its kind label, or up to its value box when it has
/// none. It takes the place of the icon padding after the icon, so that
/// the label reads as the icon's own.
pub const LABEL_GAP_AFTER_ICON: f32 = 6.0;

/// On a horizontal panel, the room in px between a kind label and its
/// item's value box, with icons on and off. It is wider than the room
/// after an icon so that a label and its value are as far apart as in
/// other COSMIC panel applets shown beside Puron; with less room the
/// label crowds its value.
pub const LABEL_GAP_BEFORE_VALUE: f32 = 12.0;

/// With kind labels shown on a horizontal panel, the room in px from an
/// item's value box to the first element of the next item: its icon with
/// icons on, else its kind label, or its box when it has no label. It
/// replaces the icon padding before that icon, and the label padding
/// after the box and before the next item, so that the items sit as far
/// apart as in other COSMIC panel applets shown beside Puron. Without it
/// a value would sit closer to the next item's label than to its own.
/// The two ends of the panel keep their own padding.
pub const LABEL_ITEM_GAP: f32 = 13.0;

/// Whether the panel runs across the screen or down its side. The
/// elements are laid out along the panel in this direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    Horizontal,
    Vertical,
}

impl Orientation {
    /// The orientation that libcosmic reports for the applet's panel.
    pub fn of(context: &Context) -> Self {
        if context.is_horizontal() {
            Orientation::Horizontal
        } else {
            Orientation::Vertical
        }
    }
}

/// The side in px of a square icon, as libcosmic suggests it for the
/// panel's size.
pub fn icon_size(context: &Context) -> u16 {
    context.suggested_size(true).0
}

/// The smallest text size in px that `TextSize::MatchPanel` gives, so that
/// the text stays readable on a very small custom panel.
pub const MATCH_TEXT_SIZE_MIN: u16 = 8;

/// The text size in px that `TextSize::MatchPanel` gives beside icons of
/// `icon_size` px: seven eighths of the icon size, rounded down, and at
/// least `MATCH_TEXT_SIZE_MIN`. At COSMIC's default panel size the icons
/// are 16 px, which gives 14 px, the size the text always had before it
/// could be set.
pub fn match_text_size(icon_size: u16) -> u16 {
    let size = u32::from(icon_size) * 7 / 8;
    (size as u16).max(MATCH_TEXT_SIZE_MIN)
}

/// The text size in px of the panel button's texts. On a dock the dock's
/// setting applies; on a panel, and on a panel of any other type, the
/// panel's setting. The other setting plays no part.
pub fn text_size(settings: &Settings, panel_type: &PanelType, icon_size: u16) -> u16 {
    let setting = match panel_type {
        PanelType::Dock => settings.dock_text_size,
        PanelType::Panel | PanelType::Other(_) => settings.panel_text_size,
    };
    setting
        .fixed_px()
        .unwrap_or_else(|| match_text_size(icon_size))
}

/// Where the applet runs, as libcosmic's applet context describes it:
/// what the panel button's plan and its button depend on besides the
/// items and the settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub orientation: Orientation,
    pub icon_size: u16,
    pub panel_type: PanelType,
    /// libcosmic's applet padding in px along the panel, inside the
    /// button.
    pub padding_along: u16,
    /// libcosmic's applet padding in px across the panel, on each side of
    /// the icons. The icon size plus twice this is the panel's thickness.
    pub padding_across: u16,
}

impl Place {
    /// The place that libcosmic's applet context describes.
    pub fn of(context: &Context) -> Place {
        let (along, across) = context.suggested_padding(true);
        Place {
            orientation: Orientation::of(context),
            icon_size: icon_size(context),
            panel_type: context.panel_type.clone(),
            padding_along: along,
            padding_across: across,
        }
    }

    /// The panel's thickness in px: its size across, the icon size plus
    /// the applet padding on both sides.
    pub fn thickness(&self) -> u16 {
        self.icon_size + 2 * self.padding_across
    }
}

/// The icon of the empty-state item: the symbolic form of Puron's app
/// icon, so that a panel with nothing pinned still shows which applet it
/// is. `make install` installs it under hicolor's `symbolic/apps` in every
/// package. Until version 1.6 the GPU temperature icon stood there.
pub const EMPTY_STATE_ICON: &str = "io.github.elalonde.Puron-symbolic";

/// The themed icon name for an icon kind. This is the only map from kinds
/// to names; the popup's section headings use it too. Each kind of device
/// has its own temperature icon, so that two pinned temperatures can be
/// told apart by the icon alone. The drive, Wi-Fi and wired network icons
/// are the COSMIC theme's; the others are Puron's own, installed under
/// hicolor. Voltage and power share one icon.
pub fn icon_name(kind: IconKind) -> &'static str {
    match kind {
        IconKind::GeneralTemperature => "puron-temperature-symbolic",
        IconKind::CpuTemperature => "puron-cpu-temperature-symbolic",
        IconKind::GpuTemperature => "puron-gpu-temperature-symbolic",
        IconKind::DriveTemperature => "drive-harddisk-system-symbolic",
        IconKind::WifiTemperature => "network-wireless-symbolic",
        IconKind::WiredNetworkTemperature => "network-wired-symbolic",
        IconKind::MemoryTemperature => "puron-memory-temperature-symbolic",
        IconKind::Fan => "puron-fan-symbolic",
        IconKind::Voltage | IconKind::Power => "puron-voltage-symbolic",
    }
}

/// The icon name for a popup section heading: the icon of the matching
/// kind, through `icon_name`. Temperature sections use the general
/// temperature icon.
pub fn section_icon_name(section: Section) -> &'static str {
    icon_name(match section {
        Section::Temperature => IconKind::GeneralTemperature,
        Section::Fan => IconKind::Fan,
        Section::Voltage => IconKind::Voltage,
        Section::Power => IconKind::Power,
    })
}

/// One element of the panel button. `item` is the index in
/// `Panel::items` of the item it was built from: a pinned reading gives
/// an optional icon or slot followed by its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Element {
    Icon {
        item: usize,
        name: &'static str,
    },
    /// An empty square of the icon's size, drawn while icons are on but
    /// the pin's icon kind is not known yet, so that its text keeps its
    /// place.
    Slot {
        item: usize,
    },
    /// The item's kind label, between its icon (when shown) and its
    /// value text. It has no box: it is as wide as its text.
    Label {
        item: usize,
        text: String,
    },
    Text {
        item: usize,
        text: String,
    },
}

/// Everything the panel button draws, as plain data. `view` builds the
/// widgets from it alone, so tests can check a plan without a display.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub orientation: Orientation,
    /// The box texts of each item, at the item's index in `Panel::items`:
    /// the texts whose width the box of the item's value text takes,
    /// although only the value is drawn. For a pin they are its box text
    /// with its unit (when it has one), then the texts for no value and
    /// for a missing value, so that each of the two fits in the box when
    /// it replaces the value. The empty-state item has none.
    pub boxes: Vec<Vec<String>>,
    pub elements: Vec<Element>,
    pub spacing: f32,
    /// The padding in px before and after each icon or slot along the
    /// panel, outside its square.
    pub icon_padding: f32,
    /// The padding in px left and right of each text, from
    /// `Panel::padding`.
    pub padding: u32,
    pub icon_size: u16,
    /// The size in px of every text, `⚠` included (see [`text_size`]).
    pub text_size: u16,
    /// Whether kind labels are shown. It changes the room around the
    /// elements and puts each value at the left of its box; while it is
    /// off the panel looks as it did before kind labels existed.
    pub kind_labels_on: bool,
    /// The number drawn over each item's icon, at the item's index in
    /// `Panel::items`, when two items' kind labels read the same. With
    /// icons off the number is written in the kind label instead, and
    /// this holds `None`.
    pub indexes: Vec<Option<usize>>,
    /// The text that shows while the cursor rests on each item, at the
    /// item's index in `Panel::items`: the device heading and the line as
    /// the popup writes them. The empty-state item has none.
    pub hovers: Vec<Option<String>>,
}

/// The plan for the items of `panel`. `Item::EmptyState`, shown when no
/// pin is of a shown class, becomes `EMPTY_STATE_ICON` alone. A pin
/// becomes its icon (or an empty slot, or nothing when icons are off)
/// followed by its kind label (when kind labels are on and it has one)
/// and its value text. The text size comes from `settings` for
/// the panel type of `place`, at every call, so that a new setting or a
/// new panel size shows at the next drawing.
pub fn plan(panel: &Panel, place: &Place, settings: &Settings) -> Plan {
    let orientation = place.orientation;
    let icon_size = place.icon_size;
    let mut elements = Vec::new();
    let mut indexes = vec![None; panel.items.len()];
    for (item, it) in panel.items.iter().enumerate() {
        match it {
            Item::EmptyState => elements.push(Element::Icon {
                item,
                name: EMPTY_STATE_ICON,
            }),
            Item::Pin { icon, value } => {
                match icon {
                    Icon::None => {}
                    Icon::Kind(k) => elements.push(Element::Icon {
                        item,
                        name: icon_name(*k),
                    }),
                    Icon::EmptySlot => elements.push(Element::Slot { item }),
                }
                let index = panel.indexes.get(item).copied().flatten();
                let label = panel.kind_labels.get(item).and_then(Option::as_ref);
                if let (true, Some(label)) = (panel.kind_labels_on, label) {
                    // Without an icon to carry the number, the label
                    // carries it, so that equal labels still differ.
                    let in_text = if *icon == Icon::None {
                        index
                    } else {
                        indexes[item] = index;
                        None
                    };
                    elements.push(Element::Label {
                        item,
                        text: kind_label_text(label, in_text),
                    });
                }
                let text = i18n::panel_value(value.as_ref().map(|v| v.as_ref()));
                elements.push(Element::Text { item, text });
            }
        }
    }
    let boxes = panel
        .items
        .iter()
        .enumerate()
        .map(|(item, it)| match it {
            Item::EmptyState => Vec::new(),
            Item::Pin { .. } => {
                let template = panel.boxes.get(item).and_then(Option::as_ref);
                let mut texts: Vec<String> = template
                    .map(|t| i18n::value_text(Some(t)))
                    .into_iter()
                    .collect();
                texts.push(i18n::value_text(None));
                texts.push(i18n::panel_value(None));
                texts
            }
        })
        .collect();
    Plan {
        orientation,
        boxes,
        elements,
        spacing: SPACING,
        icon_padding: match orientation {
            Orientation::Horizontal => ICON_PADDING_HORIZONTAL,
            Orientation::Vertical => ICON_PADDING_VERTICAL,
        },
        padding: panel.padding,
        icon_size,
        text_size: text_size(settings, &place.panel_type, icon_size),
        kind_labels_on: panel.kind_labels_on,
        indexes,
        hovers: panel
            .items
            .iter()
            .enumerate()
            .map(|(item, it)| match it {
                Item::EmptyState => None,
                Item::Pin { .. } => panel
                    .hovers
                    .get(item)
                    .and_then(Option::as_ref)
                    .map(hover_text),
            })
            .collect(),
    }
}

/// The text of a kind label: the kind, then its fact, then `index` when
/// the number is written in the label. The short kind names, the vendors,
/// the CPU package number and a drive's size read the same in every
/// language; the others come from the catalog.
pub fn kind_label_text(label: &KindLabel, index: Option<usize>) -> String {
    let mut text = match label.kind {
        LabelKind::Cpu => "CPU".to_string(),
        LabelKind::Gpu => "GPU".to_string(),
        LabelKind::Nvme => "NVMe".to_string(),
        LabelKind::Drive => fl!("panel-label-drive"),
        LabelKind::Wifi => "Wi-Fi".to_string(),
        LabelKind::Lan => "LAN".to_string(),
        LabelKind::Ram => "RAM".to_string(),
    };
    if let Some(fact) = &label.fact {
        let fact = match fact {
            Fact::Socket(n) => format!("P{n}"),
            Fact::Maximum => fl!("panel-label-max"),
            Fact::Vendor(Vendor::Amd) => "AMD".to_string(),
            Fact::Vendor(Vendor::Nvidia) => "NVIDIA".to_string(),
            Fact::Size(size) => size.clone(),
            // Fluent wraps an argument in the invisible isolation marks
            // U+2068 and U+2069. They are taken out so that the label
            // holds only the text it shows, as every other panel text
            // does.
            Fact::Core(n) => i18n_embed_fl::fl!(i18n::loader(), "panel-label-core", n = n.as_str())
                .replace(['\u{2068}', '\u{2069}'], ""),
        };
        text.push(' ');
        text.push_str(&fact);
    }
    if let Some(index) = index {
        text.push_str(&format!(" {index}"));
    }
    text
}

/// The text shown while the cursor rests on an item: its device heading,
/// a line break and its line, each written and shortened as the popup
/// writes them, but without the mark of the default line. A line with no
/// heading, such as a fan's, shows the line alone.
pub fn hover_text(hover: &Hover) -> String {
    let word = match hover.word {
        None => None,
        Some(LineWord::Composite) => Some(fl!("line-composite")),
        Some(LineWord::Package) => Some(fl!("line-package")),
        Some(LineWord::Temperature) => Some(fl!("line-temperature")),
        Some(LineWord::Maximum) => Some(fl!("row-maximum")),
        Some(LineWord::Waiting) => Some(format!("{}: {}", fl!("row-cpu"), fl!("line-waiting"))),
    };
    let line = match word {
        None => hover.name.clone(),
        Some(word) if hover.name.is_empty() => word,
        Some(word) => format!("{} {word}", hover.name),
    };
    let line = core_rows::cut_at_end(&line, NAME_LIMIT);
    match &hover.heading {
        None => line,
        Some(heading) => {
            let heading = match heading {
                Heading::Cpu => fl!("row-cpu"),
                Heading::Name(name) => name.clone(),
            };
            format!("{}\n{line}", core_rows::cut_at_end(&heading, NAME_LIMIT))
        }
    }
}

/// The widget ID of the element at `index` in `Plan::elements`, so that
/// tests can find its rectangle. For a text element that rectangle is its
/// box.
pub fn element_id(index: usize) -> Id {
    Id::new(format!("e{index}"))
}

/// The widget ID of the value text inside the box of the text element at
/// `index` in `Plan::elements`, so that tests can find the value's own
/// rectangle.
pub fn value_id(index: usize) -> Id {
    Id::new(format!("v{index}"))
}

/// The widget ID of the group that holds the elements of item `item`,
/// so that tests can find the item's rectangle: its elements with their
/// room, which is also the area of its hover text.
pub fn item_id(item: usize) -> Id {
    Id::new(format!("i{item}"))
}

/// The widget ID of the number drawn over the icon of the element at
/// `index` in `Plan::elements`, so that tests can find its rectangle.
pub fn index_id(index: usize) -> Id {
    Id::new(format!("x{index}"))
}

/// The panel button's content, built from the plan alone: a row on a
/// horizontal panel, a column on a vertical one, centred across the
/// panel. Each element sits in a container whose widget ID is
/// `element_id(index)`. That container is exactly the text's box or the
/// square's own rectangle; the padding is applied by an outer container,
/// so it is not part of the rectangle.
pub fn view<'a, M: 'a>(plan: &Plan) -> cosmic::Element<'a, M> {
    content(plan, |_, e| e)
}

/// The content of `view`, with the elements of each item in a group of
/// their own that `wrap` receives with the item's index, so that the
/// button can give each item its own hover text. The groups are laid out
/// as the elements were, so the grouping moves nothing.
fn content<'a, M: 'a>(
    plan: &Plan,
    wrap: impl Fn(usize, cosmic::Element<'a, M>) -> cosmic::Element<'a, M>,
) -> cosmic::Element<'a, M> {
    let mut groups: Vec<(usize, Vec<cosmic::Element<'a, M>>)> = Vec::new();
    for (i, e) in plan.elements.iter().enumerate() {
        let item = match e {
            Element::Icon { item, .. }
            | Element::Slot { item }
            | Element::Label { item, .. }
            | Element::Text { item, .. } => *item,
        };
        let widget = element(plan, i, e);
        match groups.last_mut() {
            Some((last, members)) if *last == item => members.push(widget),
            _ => groups.push((item, vec![widget])),
        }
    }
    let children: Vec<cosmic::Element<'a, M>> = groups
        .into_iter()
        .map(|(item, members)| {
            let group: cosmic::Element<'a, M> = match plan.orientation {
                Orientation::Horizontal => row::with_children(members)
                    .spacing(plan.spacing)
                    .align_y(Alignment::Center)
                    .into(),
                Orientation::Vertical => column::with_children(members)
                    .spacing(plan.spacing)
                    .align_x(Alignment::Center)
                    .into(),
            };
            wrap(item, container(group).id(item_id(item)).into())
        })
        .collect();
    match plan.orientation {
        Orientation::Horizontal => row::with_children(children)
            .spacing(plan.spacing)
            .align_y(Alignment::Center)
            .height(Length::Fill)
            .into(),
        Orientation::Vertical => column::with_children(children)
            .spacing(plan.spacing)
            .align_x(Alignment::Center)
            .width(Length::Fill)
            .into(),
    }
}

/// The widget of the element at `i` in the plan, with the room around it.
fn element<'a, M: 'a>(plan: &Plan, i: usize, e: &Element) -> cosmic::Element<'a, M> {
    let size = plan.icon_size;
    let around = |item: usize| room(plan, i, Room::Icon { item });
    match e {
        Element::Icon { item, name } => {
            let icon: cosmic::Element<'a, M> = icon::from_name(*name)
                .size(size)
                .symbolic(true)
                .fallback(None)
                .icon()
                .into();
            container(container(with_index(plan, i, *item, icon)).id(element_id(i)))
                .padding(around(*item))
                .into()
        }
        Element::Slot { item } => {
            let slot: cosmic::Element<'a, M> = Space::new()
                .width(Length::Fixed(f32::from(size)))
                .height(Length::Fixed(f32::from(size)))
                .into();
            container(container(with_index(plan, i, *item, slot)).id(element_id(i)))
                .padding(around(*item))
                .into()
        }
        // A kind label is one line in the value's size, font and color, so
        // that it reads as part of the value; it never wraps, as a second
        // line would make the panel thicker.
        Element::Label { text: t, .. } => container(
            container(
                text(t.clone())
                    .size(plan.text_size)
                    .wrapping(Wrapping::None)
                    .align_y(Vertical::Center),
            )
            .id(element_id(i)),
        )
        .padding(room(plan, i, Room::Label))
        .into(),
        // The box is a column of the box texts' room and the value: as
        // wide as the widest of them and as high as the value. The value
        // is at the box's right edge, or at its left edge when kind labels
        // are on, so that it stays next to its label. The text carries
        // its own vertical centring. A text taller than its room is drawn
        // from the text widget's alignment, not its row's, so without it a
        // large text would start at the top of the button and be cut only
        // at the bottom.
        Element::Text { item, text: t } => container(
            container(
                column::with_children(vec![
                    Widest::new(
                        plan.boxes
                            .get(*item)
                            .into_iter()
                            .flatten()
                            .map(|b| text(b.clone()).size(plan.text_size).into())
                            .collect(),
                    )
                    .into(),
                    container(
                        text(t.clone())
                            .size(plan.text_size)
                            .align_y(Vertical::Center),
                    )
                    .id(value_id(i))
                    .into(),
                ])
                .align_x(if plan.kind_labels_on {
                    Horizontal::Left
                } else {
                    Horizontal::Right
                }),
            )
            .id(element_id(i)),
        )
        .padding(room(plan, i, Room::Text { item: *item }))
        .into(),
    }
}

/// The square of an icon or empty slot, with the item's number over its
/// bottom-right corner when it has one. The number is a second layer of a
/// stack, so it takes no room and moves nothing. It is drawn in bold in
/// the panel's background color on a pill of the panel's text color, so
/// that it stands out from the icon under it.
fn with_index<'a, M: 'a>(
    plan: &Plan,
    i: usize,
    item: usize,
    square: cosmic::Element<'a, M>,
) -> cosmic::Element<'a, M> {
    let Some(index) = plan.indexes.get(item).copied().flatten() else {
        return square;
    };
    let index_size = index_size(plan.icon_size);
    // The pill is one line high; half of that rounds its ends fully.
    let radius = f32::from(index_size) * INDEX_LINE_HEIGHT / 2.0;
    let pill = container(
        text(index.to_string())
            .size(index_size)
            .line_height(LineHeight::Relative(INDEX_LINE_HEIGHT))
            .font(cosmic::font::bold())
            .wrapping(Wrapping::None),
    )
    .padding([0.0, 1.0])
    .id(index_id(i))
    .class(cosmic::theme::Container::custom(move |theme| {
        let c = theme.cosmic();
        container::Style {
            text_color: Some(c.bg_color().into()),
            background: Some(Background::Color(c.on_bg_color().into())),
            border: Border {
                radius: radius.into(),
                ..Border::default()
            },
            ..container::Style::default()
        }
    }));
    Stack::with_children(vec![
        square,
        container(pill)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Horizontal::Right)
            .align_y(Vertical::Bottom)
            .into(),
    ])
    .into()
}

/// The line height of the number over an icon, as a multiple of its size.
const INDEX_LINE_HEIGHT: f32 = 1.2;

/// The text size in px of the number over an icon: five eighths of the
/// icon size, rounded down, so that it covers no more than a corner.
pub fn index_size(icon_size: u16) -> u16 {
    (u32::from(icon_size) * 5 / 8) as u16
}

/// The panel button: the plan's content inside libcosmic's applet button.
/// On a horizontal panel the button is exactly as high as the panel is
/// thick, whatever the text size, so a text taller than the panel is cut
/// by the panel's edge rather than making the applet taller than the
/// panel. Its content then fills that height with no padding above or
/// below: the elements are centred in it, so the icons sit where the
/// applet padding would put them, and a text has the whole thickness of
/// the panel before it is cut. On a vertical panel the button has the
/// applet padding of `place` on all sides and takes the width of its
/// widest element.
///
/// Each item that has a hover text is wrapped in libcosmic's applet
/// tooltip, inside the button, so that each item shows its own text over
/// its own rectangle. The tooltip takes no click: the button still gets
/// every press. While the popup is open no tooltip opens, as it would
/// cover the popup. The tooltip is a surface of its own, which libcosmic
/// opens through the message that `hovering.on_surface` makes.
pub fn button<'a, M: Clone + 'static>(
    plan: &Plan,
    place: &Place,
    on_press: M,
    hovering: &Hovering<'_, M>,
) -> cosmic::Element<'a, M> {
    let (along, across) = (
        f32::from(place.padding_along),
        f32::from(place.padding_across),
    );
    let content = content(plan, |item, group| {
        match plan.hovers.get(item).cloned().flatten() {
            Some(tip) => hovering
                .context
                .applet_tooltip::<M>(group, tip, hovering.popup_open, hovering.on_surface, None)
                .into(),
            None => group,
        }
    });
    let b = button::custom(content)
        .class(cosmic::theme::Button::AppletIcon)
        .on_press(on_press);
    match plan.orientation {
        Orientation::Horizontal => b
            .padding([0.0, along])
            .height(Length::Fixed(f32::from(place.thickness())))
            .into(),
        Orientation::Vertical => b.padding([along, across]).into(),
    }
}

/// What the panel button needs to show each item's hover text:
/// libcosmic's applet context, whether the popup is open, and how to
/// wrap the tooltip's surface action in the applet's message.
pub struct Hovering<'c, M> {
    pub context: &'c Context,
    pub popup_open: bool,
    pub on_surface: fn(cosmic::surface::Action<M>) -> M,
}

/// The element whose room `room` gives, with the index of its item.
#[derive(Clone, Copy)]
enum Room {
    Icon { item: usize },
    Label,
    Text { item: usize },
}

/// The room around an element, outside its rectangle. An icon has the
/// plan's icon padding along the panel only: left and right on a
/// horizontal panel, top and bottom on a vertical one. A value box has
/// the label padding left and right. With kind labels on a horizontal
/// panel, a pin's icon is followed by `LABEL_GAP_AFTER_ICON` instead, a
/// kind label by `LABEL_GAP_BEFORE_VALUE`, and the box after a kind
/// label has no label padding before it, so that icon, label and value
/// read as one item. There, too, the first element of each item after
/// the first starts `LABEL_ITEM_GAP` after the box before it, and a box
/// with an item after it has no room of its own on that side, so that
/// the room between items is the same with icons on and off. The first
/// element and the last box keep their padding at the panel's ends. The
/// empty-state icon keeps its padding: no label or value follows it.
/// `i` is the element's index in the plan.
fn room(plan: &Plan, i: usize, element: Room) -> Padding {
    let p = plan.icon_padding;
    let pad = plan.padding as f32;
    let labels = plan.kind_labels_on && plan.orientation == Orientation::Horizontal;
    // A value box always ends its item, so an element right after one
    // starts the next item, and a box with any element after it is not
    // the last.
    let after_box = i
        .checked_sub(1)
        .and_then(|j| plan.elements.get(j))
        .is_some_and(|e| matches!(e, Element::Text { .. }));
    let lead = |edge: f32| if after_box { LABEL_ITEM_GAP } else { edge };
    let trail = if i + 1 < plan.elements.len() {
        0.0
    } else {
        pad
    };
    let has_label = |item: usize| {
        plan.elements
            .iter()
            .any(|e| matches!(e, Element::Label { item: i, .. } if *i == item))
    };
    let is_pin = |item: usize| plan.boxes.get(item).is_some_and(|b| !b.is_empty());
    let sides = |left: f32, right: f32| Padding {
        top: 0.0,
        right,
        bottom: 0.0,
        left,
    };
    match (plan.orientation, element) {
        (Orientation::Vertical, Room::Icon { .. }) => Padding {
            top: p,
            right: 0.0,
            bottom: p,
            left: 0.0,
        },
        (Orientation::Horizontal, Room::Icon { item }) if labels && is_pin(item) => {
            sides(lead(p), LABEL_GAP_AFTER_ICON)
        }
        (Orientation::Horizontal, Room::Icon { .. }) => sides(p, p),
        (_, Room::Label) if labels => sides(lead(pad), LABEL_GAP_BEFORE_VALUE),
        (_, Room::Label) => sides(pad, pad),
        (_, Room::Text { item }) if labels && has_label(item) => sides(0.0, trail),
        (_, Room::Text { .. }) if labels => sides(lead(pad), trail),
        (_, Room::Text { .. }) => sides(pad, pad),
    }
}

/// Room as wide as the widest of some texts, with no height, that draws
/// nothing. The texts are laid out in the size and font they are given,
/// so the width is exact for whatever font and language are in use and
/// Puron never measures a text itself. Over a value in a column it makes
/// the value's box as wide as the widest text the box must hold, without
/// making it higher. The texts are not drawn, nor offered to screen
/// readers, as they are never shown.
struct Widest<'a, M> {
    texts: Vec<cosmic::Element<'a, M>>,
}

impl<'a, M> Widest<'a, M> {
    fn new(texts: Vec<cosmic::Element<'a, M>>) -> Self {
        Widest { texts }
    }
}

impl<M> Widget<M, cosmic::Theme, cosmic::Renderer> for Widest<'_, M> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn children(&self) -> Vec<Tree> {
        self.texts.iter().map(Tree::new).collect()
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(&mut self.texts);
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &cosmic::Renderer, limits: &Limits) -> Node {
        let width = self
            .texts
            .iter_mut()
            .zip(&mut tree.children)
            .map(|(t, tree)| {
                t.as_widget_mut()
                    .layout(tree, renderer, limits)
                    .size()
                    .width
            })
            .fold(0.0, f32::max);
        Node::new(limits.resolve(Length::Shrink, Length::Shrink, Size::new(width, 0.0)))
    }

    fn draw(
        &self,
        _tree: &Tree,
        _renderer: &mut cosmic::Renderer,
        _theme: &cosmic::Theme,
        _style: &renderer::Style,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
    }
}

impl<'a, M: 'a> From<Widest<'a, M>> for cosmic::Element<'a, M> {
    fn from(w: Widest<'a, M>) -> Self {
        cosmic::Element::new(w)
    }
}
