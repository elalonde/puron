//! The look of the popup's pages: the color roles that their plans name,
//! the one function that turns a role into a color of the desktop theme,
//! the text styles, the icon tile of a section heading, the rounded card
//! that holds a group of items with thin dividers between them, the chip
//! behind a value that runs warm or hot, and the pill, the fully rounded
//! button or label on the card color.
//!
//! A plan never holds a color, only a role, so that the same plan is
//! drawn in light colors on a dark theme and in dark colors on a light
//! one. `color` turns each role into a color of the theme, and every
//! widget of the pages that is drawn in a role gets its color from it.
//! The pill is the one exception: `pill` and `pill_state` take its card
//! color in each state, its text color and the focus ring's accent from
//! the theme's container component and accent, so that a pill matches
//! the cards it sits on in every theme.

use cosmic::iced::alignment::{Horizontal, Vertical};
use cosmic::iced::widget::svg;
use cosmic::iced::{Alignment, Background, Border, Color, Length, Padding};
use cosmic::widget::{button, column, container, divider, icon, row, text, Id, Space};

use crate::popup::PAGE_SIDE_PADDING;

/// The padding of everything below the separator of the About and
/// Settings pages: `PAGE_SIDE_PADDING` at both sides, as on the
/// temperatures, and some room above the first block and below the last,
/// so that neither touches the separator or the popup's lower edge.
pub fn content_padding() -> Padding {
    let side = f32::from(PAGE_SIDE_PADDING);
    Padding {
        top: 12.0,
        bottom: 24.0,
        left: side,
        right: side,
    }
}

/// The color role of a text, an icon or a tile on a page of the popup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The text color of whatever holds the widget: no color is set.
    Default,
    /// The grey of secondary text: field labels, small headings, the
    /// version, a source that is off or not available, the icons of
    /// "Settings" and "About", the device names, a missing value, and the
    /// icon of a device that Puron does not tell apart.
    Muted,
    /// A source that is available.
    Success,
    /// liquidctl in the Flatpak, which cannot run the host's program, and
    /// a temperature that runs warm.
    Warning,
    /// The theme's red, for a temperature that runs hot.
    Destructive,
    /// The user's accent color: the About page's links, the Settings
    /// sections Display Options and Generic Sensor Providers, the sections
    /// Temperature and Fan, the CPU and the check mark of a pinned line.
    Accent,
    /// The Settings section GPU Sensor Providers, the section Power and a
    /// GPU.
    Purple,
    /// The Settings section Drive Sensor Providers, a drive and a memory
    /// module. Not the palette's blue, because that is the default accent
    /// and so the color of Display Options.
    Indigo,
    /// The Settings section Show Sensors, the section Voltage and a
    /// network card.
    Green,
}

/// Every role, in the order of the enum.
pub const ROLES: [Role; 9] = [
    Role::Default,
    Role::Muted,
    Role::Success,
    Role::Warning,
    Role::Destructive,
    Role::Accent,
    Role::Purple,
    Role::Indigo,
    Role::Green,
];

/// The color of `role` in `theme`, or `None` for `Role::Default`, which
/// leaves the color to the widget that holds the text.
///
/// The grey is the palette's `neutral_9` at alpha 0.7, the color that
/// libcosmic itself gives the placeholder text of a text input. The
/// palette fields are defined for each theme mode, so the same role is
/// light on a dark theme and dark on a light one; the success, warning,
/// destructive and accent colors follow the user's own choices when the
/// theme has them.
pub fn color(role: Role, theme: &cosmic::Theme) -> Option<Color> {
    let t = theme.cosmic();
    let p = &t.palette;
    let c = match role {
        Role::Default => return None,
        Role::Muted => {
            let mut grey = p.neutral_9;
            grey.alpha = 0.7;
            grey
        }
        Role::Success => t.success_color(),
        Role::Warning => t.warning_color(),
        Role::Destructive => t.destructive_color(),
        Role::Accent => t.accent_text_color(),
        Role::Purple => p.accent_purple,
        Role::Indigo => p.accent_indigo,
        Role::Green => p.accent_green,
    };
    Some(c.into())
}

/// The color of `role` in the theme that the desktop uses now.
pub fn active(role: Role) -> Option<Color> {
    color(role, &cosmic::theme::active())
}

/// A text style of libcosmic that a plan names for a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextStyle {
    /// `text::title3`: 24 px, bold.
    Title3,
    /// `text::body`: the normal text.
    Body,
    /// `text::heading`: bold body text.
    Heading,
    /// `text::caption_heading`: 12 px, semibold.
    CaptionHeading,
    /// `text::caption`: 12 px.
    Caption,
}

/// A text widget of libcosmic, before it gets its color.
pub type Text<'a> = text::Text<'a, cosmic::Theme, cosmic::Renderer>;

/// The text `content` in `style`, with no color set yet.
pub fn text_in<'a>(content: String, style: TextStyle) -> Text<'a> {
    match style {
        TextStyle::Title3 => text::title3(content),
        TextStyle::Body => text::body(content),
        TextStyle::Heading => text::heading(content),
        TextStyle::CaptionHeading => text::caption_heading(content),
        TextStyle::Caption => text::caption(content),
    }
}

/// The text widget `t` colored by `role`.
pub fn in_role<'a, M: 'a>(t: Text<'a>, role: Role) -> cosmic::Element<'a, M> {
    match active(role) {
        Some(c) => t.class(cosmic::theme::Text::Color(c)).into(),
        None => t.into(),
    }
}

/// The text `content` in `style`, colored by `role`.
pub fn styled<'a, M: 'a>(content: String, style: TextStyle, role: Role) -> cosmic::Element<'a, M> {
    in_role(text_in(content, style), role)
}

/// The text `content` in libcosmic's plain text style, the style of the
/// temperatures' names and values, colored by `role`.
pub fn plain<'a, M: 'a>(content: String, role: Role) -> cosmic::Element<'a, M> {
    in_role(text(content), role)
}

/// The lookup of the symbolic icon `name` in the icon theme, `size` px
/// square, with no fallback. libcosmic's default fallback looks a missing
/// name up again cut at each "-" from the end, so a theme without
/// `puron-cpu-temperature-symbolic` could draw the icon of `puron-cpu` or
/// `puron` in its place. Without it a missing name draws an empty square,
/// as in the panel.
pub fn icon_lookup(name: &str, size: u16) -> icon::Named {
    icon::from_name(name)
        .size(size)
        .symbolic(true)
        .fallback(None)
}

/// The symbolic icon `name` from the icon theme, `size` px square, drawn
/// in the color of `role`.
pub fn tinted_icon<'a, M: 'a>(name: &'static str, size: u16, role: Role) -> cosmic::Element<'a, M> {
    let i = icon_lookup(name, size).icon();
    match active(role) {
        Some(c) => i
            .class(cosmic::theme::Svg::custom(move |_| svg::Style {
                color: Some(c),
            }))
            .into(),
        None => i.into(),
    }
}

/// The side in px of the icon tile in front of a section heading, on the
/// temperatures and on the Settings page alike.
pub const TILE: f32 = 28.0;
/// The side in px of the icon in a tile, whatever the panel's icon size.
pub const TILE_ICON: u16 = 16;
/// The space in px between a tile and its heading text.
pub const TILE_GAP: f32 = 10.0;

/// A section heading's icon tile: `icon` at `TILE_ICON` px in the color
/// of `role`, centered on a `TILE` px square in the faint color of
/// `tile`. The square has the ID `tile_id` and the icon `icon_id`, so that
/// tests can find their rectangles.
pub fn icon_tile<'a, M: 'a>(
    icon: &'static str,
    role: Role,
    tile_id: Id,
    icon_id: Id,
) -> cosmic::Element<'a, M> {
    container(container(tinted_icon(icon, TILE_ICON, role)).id(icon_id))
        .id(tile_id)
        .width(Length::Fixed(TILE))
        .height(Length::Fixed(TILE))
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center)
        .class(cosmic::theme::Container::custom(move |t| tile(role, t)))
        .into()
}

/// The style of a section's icon tile in `theme`: the color of
/// `role`, faint enough for the icon on it to stand out (alpha 0.18 on a
/// dark theme, 0.12 on a light one, where the same color looks stronger),
/// with the theme's small corner radius.
pub fn tile(role: Role, theme: &cosmic::Theme) -> container::Style {
    let t = theme.cosmic();
    let alpha = if t.is_dark { 0.18 } else { 0.12 };
    container::Style {
        background: color(role, theme).map(|mut c| {
            c.a = alpha;
            Background::Color(c)
        }),
        border: Border {
            radius: t.radius_s().into(),
            ..Border::default()
        },
        ..container::Style::default()
    }
}

/// The side in px of the dot in front of a source's state text.
pub const DOT: f32 = 6.0;
/// The space in px between that dot and the state text.
pub const DOT_GAP: f32 = 6.0;

/// The dot in front of a source's state text, on the Settings page and the
/// About page alike: a `DOT` px disc in the color of `role`, with the ID
/// `id`.
pub fn state_dot<'a, M: 'a>(role: Role, id: Id) -> cosmic::Element<'a, M> {
    container(
        Space::new()
            .width(Length::Fixed(DOT))
            .height(Length::Fixed(DOT)),
    )
    .id(id)
    .class(cosmic::theme::Container::custom(move |t| dot(role, t)))
    .into()
}

/// The style of the round dot in front of a state line: a disc in the
/// color of `role`.
pub fn dot(role: Role, theme: &cosmic::Theme) -> container::Style {
    container::Style {
        background: color(role, theme).map(Background::Color),
        border: Border {
            radius: 3.0.into(),
            ..Border::default()
        },
        ..container::Style::default()
    }
}

/// A card: `content` on a rounded background in the component color of
/// what holds it, the look of libcosmic's settings sections. Its corner
/// radius is the theme's small radius, so the cards follow the user's
/// roundness setting as the rest of the desktop does.
pub fn card<'a, M: 'a>(
    content: impl Into<cosmic::Element<'a, M>>,
    padding: impl Into<Padding>,
) -> container::Container<'a, M, cosmic::Theme, cosmic::Renderer> {
    container(content)
        .padding(padding)
        .width(Length::Fill)
        .class(cosmic::theme::Container::List)
}

/// The space in px between the right end of an inset divider and its
/// card's right edge.
pub const DIVIDER_INSET_RIGHT: f32 = 12.0;

/// A thin line that parts two rows of a card: libcosmic's divider in the
/// theme's divider color, starting `left` px right of the card's left edge,
/// where the texts of the rows start, and stopping `DIVIDER_INSET_RIGHT`
/// short of its right edge. The line itself has the ID `id`, so that its
/// rectangle is the line's and not the padding's.
pub fn inset_divider<'a, M: 'a>(
    left: f32,
    id: Id,
) -> container::Container<'a, M, cosmic::Theme, cosmic::Renderer> {
    container(container(divider::horizontal::default()).id(id))
        .padding(Padding {
            top: 0.0,
            bottom: 0.0,
            left,
            right: DIVIDER_INSET_RIGHT,
        })
        .width(Length::Fill)
}

/// A card that holds `rows`, `spacing` px apart, with an inset divider
/// (`inset_divider` with `left`) between each two of them and none above
/// the first or below the last. The dividers have the IDs
/// `<name>-divider-<k>`, `k` counted from 1 down the card, `name` being
/// the card's own ID. libcosmic's list column is not used for it: it pads
/// its dividers by the same amount at both ends, so they cannot start at
/// the rows' text and stop short of the right edge by another amount.
pub fn divided_card<'a, M: 'a>(
    rows: Vec<cosmic::Element<'a, M>>,
    left: f32,
    name: &str,
    spacing: f32,
    padding: impl Into<Padding>,
) -> container::Container<'a, M, cosmic::Theme, cosmic::Renderer> {
    let mut children = Vec::with_capacity(2 * rows.len());
    for (k, r) in rows.into_iter().enumerate() {
        if k > 0 {
            children.push(inset_divider(left, Id::new(format!("{name}-divider-{k}"))).into());
        }
        children.push(r);
    }
    card(
        column::with_children(children)
            .spacing(spacing)
            .width(Length::Fill),
        padding,
    )
}

/// The least height in px of a row of a card, as in libcosmic's list
/// column.
pub const ROW_MIN_HEIGHT: f32 = 32.0;

/// `content` in a row at least `ROW_MIN_HEIGHT` high, on the row's vertical
/// center: a row of a card as libcosmic's list column builds it.
pub fn card_row<'a, M: 'a>(
    content: impl Into<cosmic::Element<'a, M>>,
) -> cosmic::widget::Row<'a, M, cosmic::Theme, cosmic::Renderer> {
    row::with_children(vec![
        container(content).into(),
        Space::new().height(Length::Fixed(ROW_MIN_HEIGHT)).into(),
    ])
    .align_y(Alignment::Center)
}

/// The button class of a clickable row of a card: libcosmic's list item,
/// whose hover fills the row. Only the card's first row has the card's
/// rounded top corners and only its last row the rounded bottom ones, so
/// that the hover never sticks out of the card.
pub fn list_item(first: bool, last: bool) -> cosmic::theme::Button {
    let r = cosmic::theme::active().cosmic().radius_s();
    let top = if first { [r[0], r[1]] } else { [0.0, 0.0] };
    let bottom = if last { [r[2], r[3]] } else { [0.0, 0.0] };
    cosmic::theme::Button::ListItem([top[0], top[1], bottom[0], bottom[1]])
}

/// The alpha of a chip's background, in a dark and in a light theme alike.
pub const CHIP_ALPHA: f32 = 0.15;
/// The space in px at the left and right of the text in a chip.
pub const CHIP_PADDING_X: f32 = 7.0;
/// The space in px above and below the text in a chip.
pub const CHIP_PADDING_Y: f32 = 2.0;

/// The style of a chip in `theme`: a faint background in the color of
/// `role` behind a value drawn in the full color of that role, so that a
/// temperature that runs warm or hot stands out by its shape as well as
/// its color. Its corner radius is the theme's small one, the radius of
/// the cards and tiles beside it.
pub fn chip(role: Role, theme: &cosmic::Theme) -> container::Style {
    container::Style {
        background: color(role, theme).map(|mut c| {
            c.a = CHIP_ALPHA;
            Background::Color(c)
        }),
        border: Border {
            radius: theme.cosmic().radius_s().into(),
            ..Border::default()
        },
        ..container::Style::default()
    }
}

/// The style of a pill in `theme`: the card color, which is the component
/// color of the container that holds it, fully rounded by the theme's
/// largest radius, the radius of libcosmic's standard buttons.
pub fn pill(theme: &cosmic::Theme) -> container::Style {
    let component = &theme.current_container().component;
    container::Style {
        text_color: Some(component.on.into()),
        icon_color: Some(component.on.into()),
        background: Some(Background::Color(component.base.into())),
        border: Border {
            radius: theme.cosmic().radius_xl().into(),
            ..Border::default()
        },
        ..container::Style::default()
    }
}

/// The look of a pill button in `theme`, with the background that
/// `background` picks from the component colors for the button's state.
fn pill_state(
    theme: &cosmic::Theme,
    focused: bool,
    background: fn(&cosmic::cosmic_theme::Component) -> Color,
) -> button::Style {
    let t = theme.cosmic();
    let component = &theme.current_container().component;
    let mut style = button::Style::new();
    style.background = Some(Background::Color(background(component)));
    style.text_color = Some(component.on.into());
    style.icon_color = Some(component.on.into());
    style.border_radius = t.radius_xl().into();
    // The keyboard focus ring of libcosmic's own buttons.
    if focused {
        style.outline_width = 1.0;
        style.outline_color = t.accent.base.into();
        style.border_width = 2.0;
        style.border_color = Color::TRANSPARENT;
    }
    style
}

/// The button class of a pill button: the pill's colors, with the
/// component's hover and pressed colors while the pointer is over it or
/// presses it, as a list item has.
pub fn pill_button() -> cosmic::theme::Button {
    cosmic::theme::Button::Custom {
        active: Box::new(|focused, theme| pill_state(theme, focused, |c| c.base.into())),
        disabled: Box::new(|theme| pill_state(theme, false, |c| c.base.into())),
        hovered: Box::new(|focused, theme| pill_state(theme, focused, |c| c.hover.into())),
        pressed: Box::new(|focused, theme| pill_state(theme, focused, |c| c.pressed.into())),
    }
}

/// The height in px of the button "Back" of the About and Settings pages.
pub const BACK_HEIGHT: f32 = 32.0;
/// The space in px at the left and right of the content of "Back".
pub const BACK_PADDING_X: f32 = 12.0;

/// The button "Back" of the About and Settings pages: a pill button
/// `BACK_HEIGHT` high and as wide as `content`, with `content` on its
/// vertical center.
pub fn back_button<'a, M: Clone + 'a>(
    content: impl Into<cosmic::Element<'a, M>>,
) -> button::Button<'a, M> {
    button::custom(
        container(content)
            .height(Length::Fill)
            .align_y(Vertical::Center),
    )
    .class(pill_button())
    .padding([0.0, BACK_PADDING_X])
    .height(Length::Fixed(BACK_HEIGHT))
}
