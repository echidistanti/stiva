//! The controls of the window with the measures and the shapes Stiva gives them, where they differ from the shared ones
//! in skin.rs, and the few that only Stiva has. Icons are drawn with shapes, so they do not depend on which glyphs a
//! font has.

use crate::brand::{ACCENT, ACCENT_DIM, ACCENT_DIM_HOVER, ACCENT_FILL, ACCENT_TEXT};
use crate::skin::{
    self, CARD, DANGER, DANGER_DIM, DANGER_DIM_HOVER, EDGE, FIELD, HOVER, Kind, LINE, MUTED, ON_ACCENT, T_BODY, T_CAPTION, T_SMALL, TEXT,
    WARN, col, stroke, u,
};
use gpui_kit::base::{Button as Press, Slider, SliderIndicator, SliderThumb, SliderTrack};
use gpui_kit::component::{
    Disableable as _, Theme,
    button::{Button, ButtonCustomVariant, ButtonRounded, ButtonVariants as _},
    h_flex,
    input::{Copy, Cut, Input, InputState, Paste},
    label::Label,
    menu::{DropdownMenu as _, PopupMenuItem},
    scroll::ScrollbarMode,
    slider::SliderState,
    tooltip::Tooltip,
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Bounds, BoxShadow, DefiniteLength, Div, ElementId, Entity, PathBuilder, Pixels, Role, SharedString, Toggled, Window,
    canvas, div, fill, point, px, relative, size, transparent_black,
};
use std::rc::Rc;
use std::sync::OnceLock;

/// The least height of a row that holds a control, or a label beside one.
pub const ROW: f32 = 30.0;
/// A button is as tall as the line of its text and half the text's size above and below.
const PILL: f32 = 2.362;

static LINE_HEIGHT: OnceLock<DefiniteLength> = OnceLock::new();

/// Once, before the window opens: measures the interface font, and has the scroll bars show only under the pointer.
pub fn prepare(cx: &mut App) {
    let _ = LINE_HEIGHT.set(skin::line_height(cx));
    Theme::update(cx, |t| t.scrollbar_mode = ScrollbarMode::Hover);
}

/// The height of a line of text, as a share of its size.
pub fn line() -> DefiniteLength {
    LINE_HEIGHT.get().copied().unwrap_or(relative(1.36))
}

// ---- text

/// A text the mouse can select and a screen reader finds. In a loop it needs an `.id(..)` of its own.
#[track_caller]
pub fn say(text: impl Into<SharedString>, text_size: f32, color: u32) -> Label {
    Label::new(text).selectable(true).text_size(u(text_size)).text_color(col(color)).line_height(line())
}

#[track_caller]
pub fn muted(text: impl Into<SharedString>) -> Label {
    say(text, T_CAPTION, MUTED)
}

/// A title or a name: white, where the text around it is a touch darker.
#[track_caller]
pub fn strong(text: impl Into<SharedString>, text_size: f32) -> Label {
    say(text, text_size, ON_ACCENT)
}

#[track_caller]
pub fn amber(text: impl Into<SharedString>) -> Label {
    say(text, T_CAPTION, WARN)
}

/// A text level with the first line of a row of controls.
pub fn level(text: Label) -> Div {
    h_flex().h(u(ROW)).child(text)
}

// ---- things to press

fn ring() -> Vec<BoxShadow> {
    vec![BoxShadow::new(px(0.0), px(0.0), col(ACCENT_TEXT)).spread_radius(px(2.0))]
}

/// What every hand-made control starts from: a role and a name for a screen reader, a stop of the Tab key that the page
/// scrolls to, the ring while the keyboard is on it. A click does not take the focus, so the ring stays the keyboard's.
pub fn press(id: impl Into<ElementId>, role: Role, name: impl Into<SharedString>, enabled: bool) -> Press {
    let el = Press::new(id).role(role).accessibility_label(name).disabled(!enabled).line_height(line());
    if enabled {
        el.cursor_pointer().focus_visible(|s| s.shadow(ring())).on_any_mouse_down(|_, window, _| window.prevent_default())
    } else {
        el.opacity(0.5)
    }
}

pub fn tip(el: Press, text: &'static str) -> Press {
    el.tooltip(move |window, cx| Tooltip::new(text).build(window, cx))
}

/// A rounded button. `text_size` lets the main action be bigger.
pub fn pill(id: impl Into<ElementId>, text: impl Into<SharedString>, kind: Kind, text_size: f32, cx: &App) -> Button {
    let button = skin::pill(id, text, kind, text_size, cx).h(u(text_size * PILL)).cursor_pointer();
    if kind != Kind::Danger {
        return button;
    }
    // The library draws the edge under the pointer in the colour of the variant.
    let look = ButtonCustomVariant::new(cx).color(col(DANGER)).foreground(col(DANGER)).hover(col(DANGER_DIM_HOVER)).active(col(DANGER_DIM));
    button.custom(look).bg(col(DANGER_DIM)).border_1().border_color(col(DANGER))
}

/// Switches a button off when it has nothing to do. It fades as much as everything else that is off; on its own the
/// library would leave the fill as strong as before.
pub fn only_if(enabled: bool, button: Button, kind: Kind) -> Button {
    if enabled {
        return button;
    }
    let (fill, ink) = if kind == Kind::Primary { (ACCENT_FILL, ON_ACCENT) } else { (FIELD, TEXT) };
    button.disabled(true).cursor_default().bg(col(fill)).text_color(col(ink)).opacity(0.25)
}

/// The same for the usual size of text.
pub fn button(id: impl Into<ElementId>, text: impl Into<SharedString>, kind: Kind, cx: &App) -> Button {
    pill(id, text, kind, T_BODY, cx)
}

/// A button whose panel is open, like Options.
pub fn chosen(id: impl Into<ElementId>, text: impl Into<SharedString>, cx: &App) -> Button {
    let look = ButtonCustomVariant::new(cx)
        .color(col(ACCENT))
        .foreground(col(ACCENT_TEXT))
        .hover_foreground(col(ACCENT_TEXT))
        .hover(col(ACCENT_DIM_HOVER))
        .active(col(ACCENT_DIM_HOVER));
    button(id, text, Kind::Soft, cx).custom(look).bg(col(ACCENT_DIM)).border_1().border_color(col(ACCENT))
}

/// How a tab looks: a page of the window at the top, or a part of a page.
#[derive(Clone, Copy, PartialEq)]
pub enum Tabs {
    Page,
    Part,
}

/// Plain text, underlined while it is the one showing, so it never reads as a button that does something. `count` puts
/// a number beside the name; `flash`, from 1 down to 0, draws a ring that fades around it.
pub fn tab(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    look: Tabs,
    selected: bool,
    count: usize,
    flash: f32,
    enabled: bool,
) -> Press {
    let label: SharedString = label.into();
    let (text_size, height, rule) = if look == Tabs::Page { (15.0, 36.4, 2.5) } else { (T_BODY, 33.75, 2.0) };
    let spoken: SharedString = if count > 0 { format!("{label} ({count})").into() } else { label.clone() };
    let group: SharedString = format!("tab-{label}").into();
    let badge = (count > 0).then(|| {
        h_flex()
            .justify_center()
            .px(u(6.0))
            .min_w(u(22.0))
            .h(u(20.0))
            .rounded_full()
            .bg(col(ACCENT_FILL))
            .text_size(u(T_CAPTION))
            .text_color(col(ON_ACCENT))
            .child(count.to_string())
    });
    let glow = (flash > 0.0).then(|| {
        div()
            .absolute()
            .inset(u(-(2.0 + 5.0 * (1.0 - flash))))
            .rounded(px(10.0))
            .border(px(2.5))
            .border_color(col(ACCENT_TEXT).opacity(flash))
    });
    press(id, Role::Tab, spoken, enabled)
        .aria_selected(selected)
        .group(group.clone())
        .relative()
        .flex_shrink_0()
        .h(u(height))
        .px(u(10.0))
        .gap(u(8.0))
        .text_size(u(text_size))
        .text_color(col(if selected { TEXT } else { MUTED }).opacity(if enabled { 1.0 } else { 0.5 }))
        .when(enabled && !selected, |s| s.hover(|s| s.text_color(col(TEXT))))
        .child(label)
        .children(badge)
        .child(
            div()
                .absolute()
                .bottom_0()
                .left(u(4.0))
                .right(u(4.0))
                .h(u(rule))
                .rounded(px(1.0))
                .when(selected, |s| s.bg(col(ACCENT)))
                .when(enabled && !selected, |s| s.group_hover(group, |s| s.bg(col(EDGE)))),
        )
        .children(glow)
}

/// A preset to pick: its name, one line on what it makes, and a mark when it is the chosen one and was changed.
pub fn preset_card(id: impl Into<ElementId>, name: &str, detail: String, selected: bool, modified: bool) -> Press {
    let spoken = format!("{name}, {detail}{}", if modified { ", modified" } else { "" });
    press(id, Role::RadioButton, spoken, true)
        .aria_selected(selected)
        .flex_col()
        .items_stretch()
        .justify_start()
        .w_full()
        .min_w_0()
        .relative()
        .h(u(56.0))
        .px(u(12.0))
        .pt(u(9.0))
        .rounded(px(10.0))
        .bg(col(if selected { ACCENT_DIM } else { FIELD }))
        // On the hovered fill the grey of the second line would fall under the contrast text needs.
        .text_color(col(MUTED))
        .hover(move |s| if selected { s.bg(col(ACCENT_DIM_HOVER)) } else { s.bg(col(HOVER)).text_color(col(TEXT)) })
        .child(
            h_flex()
                .items_start()
                .gap(u(8.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(u(T_BODY))
                        .text_color(col(if selected { ACCENT_TEXT } else { TEXT }))
                        .child(name.to_string()),
                )
                .when(modified, |s| {
                    s.child(
                        div().flex_shrink_0().pt(u(1.0)).text_size(u(T_SMALL)).text_color(col(WARN)).child(crate::strings::PRESET_MODIFIED),
                    )
                }),
        )
        .child(div().mt(u(2.0)).truncate().text_size(u(T_SMALL)).child(detail))
        .when(selected, |s| s.child(edge(10.0, 1.5, ACCENT)))
}

/// An outline of `width` points along the inside of what it is put in, which has to be `relative`. The border of an
/// element is rounded down to whole pixels, and would lose the half that makes this one stand out.
pub fn edge(radius: f32, width: f32, color: u32) -> impl IntoElement {
    let ring = move |b: Bounds<Pixels>, inset: f32, strength: f32, window: &mut Window| {
        let r = Bounds::from_corners(b.origin + point(px(inset), px(inset)), b.bottom_right() - point(px(inset), px(inset)));
        let color = col(color).opacity(strength);
        window.paint_quad(fill(r, transparent_black()).corner_radii(px(radius - inset)).border_widths(px(1.0)).border_color(color));
    };
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let whole = width.floor();
            for n in 0..whole as u32 {
                ring(b, n as f32, 1.0, window);
            }
            if width > whole {
                ring(b, whole, width - whole, window);
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

/// A full-width row that opens and closes part of the window: a triangle, the name and, while it is closed, a grey
/// line saying what is inside.
pub fn disclosure(id: &'static str, label: &'static str, detail: String, open: bool) -> Press {
    press(id, Role::Button, label, true)
        .aria_expanded(open)
        .group(id)
        .justify_start()
        .w_full()
        .h(u(34.0))
        .px(u(10.0))
        .rounded(px(8.0))
        .hover(|s| s.bg(col(FIELD)))
        .child(chevron(open, id))
        .child(div().flex_shrink_0().pl(u(10.0)).text_size(u(T_BODY)).text_color(col(TEXT)).child(label))
        .when(!open, |s| {
            s.child(div().flex_1().min_w_0().truncate().pl(u(14.0)).text_size(u(T_CAPTION)).text_color(col(MUTED)).child(detail))
        })
}

/// The triangle of something that opens: pointing right when closed, down when open. Grey while closed, unless the
/// pointer is on the `group` it belongs to.
pub fn chevron(open: bool, group: impl Into<SharedString>) -> Div {
    div()
        .flex_shrink_0()
        .size(u(12.0))
        .text_color(col(if open { TEXT } else { MUTED }))
        .group_hover(group, |s| s.text_color(col(TEXT)))
        .child(triangle(open, 4.5, 2.75, 12.0))
}

/// A triangle in the colour of the text around it, on a drawing `side` points wide: `long` and `short` are half of its
/// two sides.
fn triangle(open: bool, long: f32, short: f32, side: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let (c, k) = (b.center(), b.size.width / side);
            let at = |x: f32, y: f32| c + point(k * x, k * y);
            let points = if open {
                [at(-long, -short), at(long, -short), at(0.0, short)]
            } else {
                [at(-short, -long), at(short, 0.0), at(-short, long)]
            };
            let ink = window.text_style().color;
            let mut path = PathBuilder::fill();
            path.add_polygon(&points, true);
            if let Ok(path) = path.build() {
                window.paint_path(path, ink);
            }
        },
    )
    .size_full()
}

/// The line that folds a part of a card away: a small triangle and a name. What it holds goes in `folded`.
pub fn fold(id: &'static str, label: &'static str, text_size: f32, color: u32, open: bool) -> Press {
    press(id, Role::Button, label, true)
        .aria_expanded(open)
        .cursor_default()
        .self_start()
        .justify_start()
        .h(u(ROW))
        .text_size(u(text_size))
        .text_color(col(color))
        .child(div().size(u(18.0)).text_color(col(TEXT)).child(triangle(open, 3.0, 3.0, 18.0)))
        .child(label)
}

/// What a fold holds, under its line and a little to the right of it, with a rule along its side.
pub fn folded(body: impl IntoElement) -> Div {
    let rule = div().absolute().left(u(8.5)).top_0().bottom_0().w(px(1.0)).bg(col(LINE));
    div().relative().w_full().pl(u(18.0)).child(rule).child(body)
}

/// A checkbox with its label after it. `name` is what a screen reader says, for the one that has no label.
pub fn check(id: impl Into<ElementId>, name: impl Into<SharedString>, label: impl Into<SharedString>, on: bool, enabled: bool) -> Press {
    let (name, label): (SharedString, SharedString) = (name.into(), label.into());
    let group: SharedString = format!("check-{name}").into();
    press(id, Role::CheckBox, name, enabled)
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .cursor_default()
        .group(group.clone())
        .justify_start()
        .min_w_0()
        .min_h(u(ROW))
        .gap(u(4.0))
        .child(
            div()
                .flex_shrink_0()
                .size(u(14.0))
                .rounded(px(4.0))
                .border_1()
                .border_color(col(EDGE))
                .bg(col(FIELD))
                .when(enabled, |s| s.group_hover(group, |s| s.bg(col(HOVER)).border_color(col(MUTED))))
                .when(on, |s| {
                    s.child(
                        canvas(
                            |_, _, _| (),
                            |b, _, window, _| {
                                let k = b.size.width / 12.0;
                                let at = |x: f32, y: f32| b.origin + point(k * x, k * y);
                                stroke(window, &[at(1.8, 5.4), at(5.3, 9.6), at(10.0, 1.2)], 1.2, col(TEXT));
                            },
                        )
                        .size_full(),
                    )
                }),
        )
        .when(!label.is_empty(), |s| s.child(div().min_w_0().text_size(u(T_BODY)).text_color(col(TEXT)).child(whole(&label))))
}

/// A text that may take two lines, which end only at a space: GPUI would also end one after the bar of "192 kb/s".
pub fn whole(text: &str) -> SharedString {
    text.replace('/', "/\u{2060}").into()
}

/// Size of the small round buttons: the default for a control on a desktop, 28 points.
pub const SMALL_BUTTON: f32 = 28.0;

/// A round "x" to close something. `label` is what a screen reader says and what the tooltip shows.
pub fn close(id: impl Into<ElementId>, label: &'static str) -> Press {
    let el = press(id, Role::Button, label, true)
        .flex_shrink_0()
        .size(u(SMALL_BUTTON))
        .rounded_full()
        .text_color(col(MUTED))
        .hover(|s| s.bg(col(FIELD)).text_color(col(TEXT)))
        .child(
            canvas(
                |_, _, _| (),
                |b, _, window, _| {
                    let (c, d) = (b.center(), b.size.width * (4.5 / SMALL_BUTTON));
                    let ink = window.text_style().color;
                    stroke(window, &[c + point(-d, -d), c + point(d, d)], 1.6, ink);
                    stroke(window, &[c + point(-d, d), c + point(d, -d)], 1.6, ink);
                },
            )
            .size_full(),
        );
    tip(el, label)
}

// ---- fields

/// One line of a list to choose from.
pub struct Choice {
    label: SharedString,
    on: bool,
    enabled: bool,
}

pub fn choice(label: impl Into<SharedString>, on: bool) -> Choice {
    Choice { label: label.into(), on, enabled: true }
}

impl Choice {
    pub fn enabled(mut self, enabled: bool) -> Choice {
        self.enabled = enabled;
        self
    }
}

/// A field `width` points wide that opens a list to choose from, showing `shown` while it is closed. Without choices
/// it is greyed out.
pub fn pick(
    id: &'static str,
    name: &'static str,
    shown: impl Into<SharedString>,
    width: f32,
    choices: Vec<Choice>,
    cx: &App,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let shown: SharedString = shown.into();
    let (choices, on_pick) = (Rc::new(choices), Rc::new(on_pick));
    let look = ButtonCustomVariant::new(cx).color(col(MUTED)).foreground(col(TEXT)).hover(col(HOVER)).active(col(skin::PRESSED));
    Button::new(id)
        .accessibility_label(format!("{name}: {shown}"))
        .custom(look)
        .rounded(ButtonRounded::Size(px(9.0)))
        .flex_shrink_0()
        .w(u(width))
        .h(u(32.0))
        .px(u(11.0))
        .bg(col(FIELD))
        .border_1()
        .border_color(col(EDGE))
        .disabled(choices.is_empty())
        .child(div().flex_1().min_w_0().truncate().text_size(u(T_BODY)).line_height(line()).mr(u(-8.0)).child(shown))
        .child(div().flex_shrink_0().size(u(14.0)).text_color(col(TEXT)).child(triangle(true, 4.9, 3.15, 14.0)))
        .dropdown_menu(move |menu, window, _| {
            let zoom = window.rem_size() / px(16.0);
            let menu = menu.min_w(px(width * zoom)).max_h(px(211.0 * zoom)).scrollable(true).accessibility_label(name);
            choices.iter().enumerate().fold(menu, |menu, (n, c)| {
                let act = on_pick.clone();
                menu.item(list_line(c.label.clone(), c.on, c.enabled).on_click(move |_, window, cx| act(n, window, cx)))
            })
        })
        .into_any_element()
}

/// One line of a list to choose from, highlighted while it is the choice in use.
fn list_line(label: SharedString, on: bool, enabled: bool) -> PopupMenuItem {
    let spoken: SharedString = if on { format!("{label}, selected").into() } else { label.clone() };
    PopupMenuItem::element(move |_, _| {
        h_flex().flex_1().h(u(36.0)).mx(u(-6.0)).child(
            h_flex()
                .flex_1()
                .h(u(32.0))
                .px(u(10.7))
                .rounded(px(9.0))
                .border_1()
                .border_color(if on { col(EDGE) } else { transparent_black() })
                .line_height(line())
                .text_size(u(T_BODY))
                .text_color(col(if on { ACCENT_TEXT } else { TEXT }))
                .when(on, |s| s.bg(col(ACCENT_DIM)))
                .when(!enabled, |s| s.opacity(0.5))
                .child(label.clone()),
        )
    })
    .accessibility_label(spoken)
    .disabled(!enabled)
}

/// One line of the menu under a button.
pub fn menu_line(label: impl Into<SharedString>) -> PopupMenuItem {
    let label: SharedString = label.into();
    let spoken = label.clone();
    PopupMenuItem::element(move |_, _| {
        h_flex().flex_1().h(u(34.0)).mx(u(-4.3)).line_height(line()).text_size(u(T_BODY)).text_color(col(TEXT)).child(label.clone())
    })
    .accessibility_label(spoken)
}

/// A field for one line of text, `width` points wide, with Cut, Copy and Paste on the right button. `lit` while it has
/// the keyboard.
pub fn field(state: &Entity<InputState>, name: impl Into<SharedString>, width: f32, lit: bool) -> Div {
    let input = Input::new(state)
        .aria_label(name)
        .focus_bordered(false)
        .border_color(col(if lit { ACCENT_TEXT } else { EDGE }))
        .context_menu(|menu, _, _| {
            let [cut, copy, paste] = crate::strings::EDIT_MENU;
            menu.menu(cut, Box::new(Cut)).menu(copy, Box::new(Copy)).menu(paste, Box::new(Paste))
        })
        .bg(col(FIELD))
        .px(u(9.0))
        .text_size(u(T_BODY));
    div().flex_shrink_0().w(u(width)).h(u(32.0)).child(input)
}

/// A rail 100 points long with a handle on it.
pub fn slider(state: &Entity<SliderState>, name: &'static str, window: &mut Window, cx: &mut App) -> AnyElement {
    let focus = window.use_keyed_state(("slider-focus", state.entity_id()), cx, |_, cx| cx.focus_handle()).read(cx).clone();
    let lit = focus.is_focused(window) && window.last_input_was_keyboard();
    let part = state.read(cx).percentage().end;
    let (rail, grip) = (100.0, 18.0);
    let handle = SliderThumb::new(state)
        .absolute()
        .top_0()
        .left(relative(part))
        .ml(u(-grip / 2.0))
        .w(u(grip))
        .h(u(24.0))
        .rounded(px(9.0))
        .border_1()
        .border_color(col(TEXT))
        .bg(col(FIELD))
        .hover(|s| s.bg(col(HOVER)))
        .when(lit, |s| s.shadow(ring()));
    Slider::new(state)
        .accessibility_label(name)
        .track_focus(&focus.tab_index(0).tab_stop(true))
        .relative()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .w(u(rail))
        .h(u(32.0))
        .child(div().absolute().left_0().top(u(12.0)).w_full().h(u(8.0)).rounded_full().bg(col(FIELD)))
        .child(SliderTrack::new(state).w(u(rail - grip)).h(u(24.0)).child(SliderIndicator::new(state).relative().size_full().child(handle)))
        .into_any_element()
}

// ---- shapes

/// A rounded box for one block of the window.
pub fn card(outline: u32) -> Div {
    v_flex().w_full().p(u(12.0)).rounded(px(12.0)).bg(col(CARD)).border_1().border_color(col(outline))
}

/// A mark that cannot be clicked: a filled box with a tick for what is kept, an empty one for what is left out.
pub fn tick(on: bool) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let k = b.size.width / 14.0;
            let r = Bounds::centered_at(b.center(), size(k * 13.0, k * 13.0));
            if on {
                window.paint_quad(fill(r, col(ACCENT_FILL)).corner_radii(px(4.0)));
                let at = |x: f32, y: f32| r.center() + point(k * x, k * y);
                stroke(window, &[at(-3.5, 0.2), at(-1.0, 2.8), at(3.8, -2.6)], 1.7, col(ON_ACCENT));
            } else {
                window.paint_quad(fill(r, transparent_black()).corner_radii(px(4.0)).border_widths(px(1.2)).border_color(col(LINE)));
            }
        },
    )
    .flex_shrink_0()
    .size(u(14.0))
}

/// Two stacked containers in outline, for an empty source.
pub fn empty_icon(hot: bool) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let (c, k) = (b.center(), b.size.width / 84.0);
            let ink = col(if hot { ACCENT_TEXT } else { LINE });
            for (y, w, h, bars) in [(14.0, 72.0, 28.0, 6), (-14.0, 54.0, 24.0, 4)] {
                // The outline runs along the middle of the edge, so it reaches half its width outside.
                let r = Bounds::centered_at(c + point(px(0.0), k * y), size(k * (w + 2.5), k * (h + 2.5)));
                window.paint_quad(fill(r, transparent_black()).corner_radii(k * 7.0).border_widths(k * 2.5).border_color(ink));
                for n in 0..bars {
                    let x = w * ((n as f32 + 1.0) / (bars as f32 + 1.0) - 0.5);
                    window.paint_quad(fill(Bounds::centered_at(c + point(k * x, k * y), size(k * 2.0, k * (h - 14.0))), ink));
                }
            }
        },
    )
    .flex_shrink_0()
    .w(u(84.0))
    .h(u(70.0))
}
