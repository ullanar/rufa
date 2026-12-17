use iced::widget::Widget;
use iced::widget::{button, column, container, image, row, space, text};
use iced::{Color, Length};
use rufa_data::icons::Kind;
use rufa_data::{AttrLabel, Game, Info};

use super::{fit, stats};
use crate::fmt;
use crate::theme;
use crate::ui::Add;
use crate::ui::{self, El};
use crate::{App, Doc, ItemTab, Message};

pub const WINDOW_WIDTH: f32 = 760.0;
pub const WINDOW_HEIGHT: f32 = 600.0;

const BASE_COLUMN: f32 = 110.0;
const VALUE_COLUMN: f32 = 130.0;
const VARIANT_NAME: f32 = 200.0;
const VARIANT_CELL: f32 = 100.0;
const VARIANT_PRICE: f32 = 72.0;

/// Dogma unit ids, as `dogmaUnits` of the SDE numbers them.
mod unit {
    pub const METERS: i32 = 1;
    pub const MILLISECONDS: i32 = 101;
    pub const MULTIPLIER: i32 = 104;
    pub const PERCENT: i32 = 105;
    pub const INVERSE_ABSOLUTE_PERCENT: i32 = 108;
    pub const MODIFIER_PERCENT: i32 = 109;
    pub const INVERSE_MODIFIER_PERCENT: i32 = 111;
    pub const GROUP: i32 = 115;
    pub const TYPE: i32 = 116;
    pub const SIZE_CLASS: i32 = 117;
    pub const ATTRIBUTE: i32 = 119;
    pub const REAL_PERCENT: i32 = 121;
    pub const MODIFIER_RELATIVE_PERCENT: i32 = 124;
    pub const ABSOLUTE_PERCENT: i32 = 127;
    pub const SLOT: i32 = 136;
    pub const BOOLEAN: i32 = 137;
    pub const BONUS: i32 = 139;
    pub const LEVEL: i32 = 140;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change {
    Same,
    Better,
    Worse,
}

impl Change {
    fn of(value: f64, against: f64, high_is_good: bool) -> Change {
        if (value - against).abs() <= 1e-9 {
            Change::Same
        } else if (value > against) == high_is_good {
            Change::Better
        } else {
            Change::Worse
        }
    }

    fn color(self, same: Color) -> Color {
        match self {
            Change::Same => same,
            Change::Better => theme::SUCCESS_TEXT,
            Change::Worse => theme::DANGER_TEXT,
        }
    }

    /// The value with an arrow for its direction.
    fn mark(self, shown: String) -> String {
        match self {
            Change::Same => shown,
            Change::Better => format!("\u{25b4} {shown}"),
            Change::Worse => format!("\u{25be} {shown}"),
        }
    }
}

fn percent(value: f64) -> String {
    format!("{}%", fmt::trim(value, 2))
}

fn signed(shown: String, value: f64) -> String {
    if value > 0.0 {
        format!("+{shown}")
    } else {
        shown
    }
}

/// An attribute value in the form its unit asks for.
pub fn shown(game: &Game, label: &AttrLabel, value: f64) -> String {
    match label.unit_id {
        unit::MILLISECONDS => fmt::seconds(value / 1000.0),
        unit::METERS => fmt::distance(value),
        unit::MULTIPLIER => format!("{}x", fmt::trim(value, 3)),
        unit::INVERSE_ABSOLUTE_PERCENT | unit::INVERSE_MODIFIER_PERCENT => {
            percent((1.0 - value) * 100.0)
        }
        unit::MODIFIER_PERCENT => {
            let change = (value - 1.0) * 100.0;
            signed(percent(change), change)
        }
        unit::ABSOLUTE_PERCENT => percent(value * 100.0),
        unit::PERCENT | unit::REAL_PERCENT => percent(value),
        unit::MODIFIER_RELATIVE_PERCENT => signed(percent(value), value),
        unit::GROUP => game.catalog.group_name(value as i32).to_string(),
        unit::TYPE => game.type_name(value as i32).to_string(),
        unit::ATTRIBUTE => game
            .catalog
            .attr_label(value as i32)
            .map(|l| l.display_name.clone())
            .unwrap_or_default(),
        unit::SIZE_CLASS => match value as i32 {
            1 => "Small".to_string(),
            2 => "Medium".to_string(),
            3 => "Large".to_string(),
            4 => "X-Large".to_string(),
            other => other.to_string(),
        },
        unit::BOOLEAN => if value != 0.0 { "Yes" } else { "No" }.to_string(),
        unit::BONUS => signed(fmt::trim(value, 2), value),
        unit::SLOT | unit::LEVEL => fmt::trim(value, 2),
        _ => format!("{} {}", fmt::trim(value, 2), label.unit)
            .trim_end()
            .to_string(),
    }
}

struct Line {
    name: String,
    base: String,
    value: String,
    change: Change,
}

fn lines(game: &Game, doc: &Doc, i: usize) -> Vec<Line> {
    let Some(result) = doc.doc.calc.items.get(i) else {
        return Vec::new();
    };
    let mut lines: Vec<Line> = result
        .attributes
        .iter()
        .filter_map(|(id, value)| {
            let label = game.catalog.attr_label(*id)?;
            if !label.published || label.display_name.is_empty() {
                return None;
            }
            Some(Line {
                name: label.display_name.clone(),
                base: shown(game, label, value.base),
                value: shown(game, label, value.value),
                change: Change::of(value.value, value.base, label.high_is_good),
            })
        })
        .collect();
    lines.sort_by(|a, b| a.name.cmp(&b.name));
    lines
}

fn column_head<'a>(name: &'a str, width: Length) -> El<'a> {
    container(ui::label(name).color(theme::MUTED))
        .clip(true)
        .width(width)
        .align_x(if width == Length::Fill {
            iced::alignment::Horizontal::Left
        } else {
            iced::alignment::Horizontal::Right
        })
        .boxed()
}

fn cell<'a>(shown: String, color: Color, width: f32) -> El<'a> {
    container(
        text(shown)
            .size(ui::BODY)
            .font(theme::UI_MEDIUM)
            .color(color)
            .wrapping(text::Wrapping::None),
    )
    .clip(true)
    .width(width)
    .align_x(iced::alignment::Horizontal::Right)
    .boxed()
}

fn name_cell<'a>(name: String, color: Color) -> El<'a> {
    container(
        text(name)
            .size(ui::BODY)
            .color(color)
            .wrapping(text::Wrapping::None),
    )
    .clip(true)
    .width(Length::Fill)
    .boxed()
}

/// Every published attribute as the fit leaves it, beside what the type
/// starts with wherever the two differ.
fn attributes<'a>(game: &Game, doc: &Doc, i: usize) -> El<'a> {
    let lines = lines(game, doc, i);
    if lines.is_empty() {
        return ui::muted("This item has no attributes to show.").boxed();
    }
    let mut col = ui::col();
    col = col.add(
        container(
            row![
                column_head("Attribute", Length::Fill),
                column_head("Base", Length::Fixed(BASE_COLUMN)),
                column_head("Fitted", Length::Fixed(VALUE_COLUMN)),
            ]
            .spacing(ui::PAD_WIDE),
        )
        .padding(iced::Padding {
            top: 0.0,
            right: ui::PAD,
            bottom: ui::GAP,
            left: ui::PAD,
        }),
    );
    for (n, line) in lines.into_iter().enumerate() {
        let base = if line.change == Change::Same {
            String::new()
        } else {
            line.base
        };
        let value = line.change.mark(line.value);
        let stripe = if n % 2 == 0 {
            theme::OVERLAY
        } else {
            theme::RAISED
        };
        col = col.add(
            container(
                row![
                    name_cell(line.name, theme::TEXT_SECONDARY),
                    container(
                        text(base)
                            .size(ui::SMALL)
                            .color(theme::MUTED)
                            .wrapping(text::Wrapping::None),
                    )
                    .clip(true)
                    .width(BASE_COLUMN)
                    .align_x(iced::alignment::Horizontal::Right),
                    cell(value, line.change.color(theme::TEXT), VALUE_COLUMN),
                ]
                .spacing(ui::PAD_WIDE)
                .align_y(iced::Alignment::Center),
            )
            .height(ui::STAT_ROW)
            .padding([0.0, ui::PAD])
            .align_y(iced::Alignment::Center)
            .style(theme::rounded(stripe, 3.0)),
        );
    }
    col.boxed()
}

/// The attributes at the width of the statistics pane: one value column.
fn attributes_narrow<'a>(game: &Game, doc: &Doc, i: usize) -> El<'a> {
    let mut col = ui::col().spacing(1);
    for line in lines(game, doc, i) {
        col = col.add(
            row![
                container(
                    text(line.name)
                        .size(ui::SMALL)
                        .color(theme::TEXT_SECONDARY)
                        .wrapping(text::Wrapping::None),
                )
                .clip(true)
                .width(Length::Fill),
                text(line.change.mark(line.value))
                    .size(ui::SMALL)
                    .font(theme::UI_MEDIUM)
                    .color(line.change.color(theme::TEXT))
                    .wrapping(text::Wrapping::None),
            ]
            .spacing(ui::GAP_ROW)
            .align_y(iced::Alignment::Center),
        );
    }
    col.boxed()
}

fn base_values(game: &Game, type_id: i32) -> std::collections::BTreeMap<i32, f64> {
    game.sde
        .get_dogma_attributes(type_id)
        .into_iter()
        .flatten()
        .map(|a| (a.attribute_id(), f64::from(a.value())))
        .collect()
}

/// The attributes that tell the variants of one module apart, in id order,
/// without the tech and meta levels.
fn differing(game: &Game, values: &[std::collections::BTreeMap<i32, f64>]) -> Vec<i32> {
    let mut ids: std::collections::BTreeSet<i32> = Default::default();
    for map in values {
        ids.extend(map.keys().copied());
    }
    ids.into_iter()
        .filter(|id| {
            let Some(label) = game.catalog.attr_label(*id) else {
                return false;
            };
            if !label.published
                || label.display_name.is_empty()
                || matches!(
                    label.name.as_str(),
                    "techLevel" | "metaLevel" | "metaGroupID"
                )
            {
                return false;
            }
            let first = values[0].get(id);
            values.iter().any(|map| map.get(id) != first)
        })
        .collect()
}

pub fn variants_of(game: &'static Game, type_id: i32) -> &'static [rufa_data::TypeRef] {
    match game.sde.get_type(type_id) {
        Some(ty) => game.catalog.variations(ty.market_group_id(), ty.group_id()),
        None => &[],
    }
}

/// One row per variant and one column per attribute that differs, each cell
/// marked better or worse than the fitted one. A press swaps the module.
fn variations<'a>(app: &App, game: &'static Game, doc: &Doc, i: usize, width: f32) -> El<'a> {
    let current = doc.doc.fit.items[i].type_id;
    let variants = variants_of(game, current);
    if variants.len() < 2 {
        return ui::muted("This item has no variations.").boxed();
    }
    let values: Vec<_> = variants.iter().map(|v| base_values(game, v.id)).collect();
    let own = base_values(game, current);
    let all = differing(game, &values);
    let room = width - VARIANT_NAME - VARIANT_PRICE - 2.0 * ui::PAD;
    let fits = ((room / (VARIANT_CELL + ui::PAD_WIDE)) as usize).max(1);
    let hidden = all.len().saturating_sub(fits);
    let columns: Vec<(i32, &AttrLabel)> = all
        .into_iter()
        .take(fits)
        .filter_map(|id| Some((id, game.catalog.attr_label(id)?)))
        .collect();

    let mut head = row![column_head("Variant", Length::Fill)].spacing(ui::PAD_WIDE);
    for (_, label) in &columns {
        head = head.add(column_head(
            &label.display_name,
            Length::Fixed(VARIANT_CELL),
        ));
    }
    head = head.add(column_head("Price", Length::Fixed(VARIANT_PRICE)));
    let mut col = ui::col().spacing(1);
    col = col.add(container(head).padding([0.0, ui::PAD]));

    for (group, ids) in fit::meta_groups(game, variants) {
        col = col.add(
            container(ui::label(group).color(theme::MUTED)).padding(iced::Padding {
                top: ui::PAD,
                right: ui::PAD,
                bottom: ui::TIGHT,
                left: ui::PAD,
            }),
        );
        for (id, name) in ids {
            let on = id == current;
            let Some(at) = variants.iter().position(|v| v.id == id) else {
                continue;
            };
            let mut line = row![name_cell(
                name.to_string(),
                if on { theme::ACCENT } else { theme::TEXT }
            )]
            .spacing(ui::PAD_WIDE)
            .align_y(iced::Alignment::Center);
            for (attribute, label) in &columns {
                let (shown, color) = match values[at].get(attribute) {
                    Some(value) => {
                        let change = match own.get(attribute) {
                            Some(mine) => Change::of(*value, *mine, label.high_is_good),
                            None => Change::Same,
                        };
                        (
                            change.mark(shown(game, label, *value)),
                            change.color(if on {
                                theme::TEXT
                            } else {
                                theme::TEXT_SECONDARY
                            }),
                        )
                    }
                    None => ("-".to_string(), theme::FAINT),
                };
                line = line.add(cell(shown, color, VARIANT_CELL));
            }
            let price = match app.prices.get(id) {
                Some(price) => fmt::short(price),
                None => String::new(),
            };
            line = line.add(
                container(
                    text(price)
                        .size(ui::SMALL)
                        .color(theme::MUTED)
                        .wrapping(text::Wrapping::None),
                )
                .width(VARIANT_PRICE)
                .align_x(iced::alignment::Horizontal::Right),
            );
            col = col.add(
                button(line)
                    .padding([0.0, ui::PAD])
                    .height(ui::LIST_ROW)
                    .width(Length::Fill)
                    .style(theme::list_item(on))
                    .on_press(Message::ReplaceItem(i, id)),
            );
        }
    }
    if hidden > 0 {
        col = col.add(
            container(ui::muted(format!(
                "{hidden} more attributes differ; widen the window to see them."
            )))
            .padding([ui::PAD, ui::PAD]),
        );
    }
    col.boxed()
}

fn head<'a>(app: &'a App, game: &Game, doc: &'a Doc, i: usize) -> El<'a> {
    let item = &doc.doc.fit.items[i];
    let group = game
        .sde
        .get_type(item.type_id)
        .map(|ty| game.catalog.group_name(ty.group_id()).to_string())
        .unwrap_or_default();
    let picture: El<'a> = match app.icon(Kind::Icon, item.type_id) {
        Some(handle) => image(handle)
            .width(32)
            .height(32)
            .border_radius(3.0)
            .boxed(),
        None => space().width(32).height(32).boxed(),
    };
    let mut line = row![
        picture,
        column![
            ui::title(app.type_name(item.type_id)),
            ui::small(group).color(theme::MUTED),
        ]
        .spacing(ui::TIGHT)
        .width(Length::Fill),
    ]
    .spacing(ui::PAD_WIDE)
    .align_y(iced::Alignment::Center);
    if let Some(price) = app.item_price(item) {
        line = line.add(ui::value(format!("{} ISK", fmt::short(price))));
    }
    line = line.add(
        button(text("\u{d7}").size(ui::TITLE))
            .padding(ui::pill_tight(ui::PAD))
            .style(theme::ghost)
            .on_press(Message::ItemStats(None)),
    );
    line.boxed()
}

fn can_mutate(game: &Game, doc: &Doc, i: usize) -> bool {
    let item = &doc.doc.fit.items[i];
    let base = item
        .mutation
        .as_ref()
        .map(|m| m.base)
        .unwrap_or(item.type_id);
    !rufa_sim::edit::mutaplasmids_for(&game.sde, base).is_empty()
}

/// The card of the item window: what the item is, then one tab of detail.
pub fn window<'a>(app: &'a App, doc: &'a Doc, i: usize, width: f32) -> El<'a> {
    let Ok(game) = &app.game else {
        return space().boxed();
    };
    let game: &'static Game = game;
    let count = variants_of(game, doc.doc.fit.items[i].type_id).len();
    let mutable = can_mutate(game, doc, i);
    let tab = match app.item_tab {
        ItemTab::Variations if count < 2 => ItemTab::Attributes,
        ItemTab::Mutation if !mutable => ItemTab::Attributes,
        tab => tab,
    };
    let mut tabs = vec![(
        "Attributes".to_string(),
        tab == ItemTab::Attributes,
        Message::ItemTab(ItemTab::Attributes),
    )];
    if count > 1 {
        tabs.push((
            format!("Variations  {count}"),
            tab == ItemTab::Variations,
            Message::ItemTab(ItemTab::Variations),
        ));
    }
    if mutable {
        tabs.push((
            "Mutation".to_string(),
            tab == ItemTab::Mutation,
            Message::ItemTab(ItemTab::Mutation),
        ));
    }
    let inner = width - 2.0 * ui::PAD_WIDE - SCROLL_STRIP;
    let body: El<'a> = match tab {
        ItemTab::Attributes => column![
            stats::toggle_controls(game, doc, i),
            attributes(game, doc, i)
        ]
        .spacing(ui::GAP_ROW)
        .boxed(),
        ItemTab::Variations => variations(app, game, doc, i, inner),
        ItemTab::Mutation => stats::mutation_controls(app, game, doc, i),
    };
    column![
        head(app, game, doc, i),
        ui::segmented_wide(tabs),
        ui::scroll(container(body).padding(iced::Padding {
            top: 0.0,
            right: SCROLL_STRIP,
            bottom: 0.0,
            left: 0.0,
        }))
        .height(Length::Fill),
    ]
    .spacing(ui::PAD_WIDE)
    .boxed()
}

const SCROLL_STRIP: f32 = 10.0;

/// The selected item inside the statistics pane: its controls and its
/// numbers, with the wide tables one press away in the window.
pub fn pane<'a>(app: &'a App, doc: &'a Doc, i: usize) -> El<'a> {
    let Ok(game) = &app.game else {
        return space().boxed();
    };
    let game: &'static Game = game;
    let item = &doc.doc.fit.items[i];
    let count = variants_of(game, item.type_id).len();
    let open = |label: String, msg: Message| {
        button(text(label).size(ui::SMALL))
            .padding(ui::pill(ui::PAD))
            .style(theme::secondary)
            .on_press(msg)
    };
    let mut actions = ui::line().spacing(ui::GAP);
    actions = actions.add(open("Details".to_string(), Message::ItemStats(Some(i))));
    if count > 1 {
        actions = actions.add(open(
            format!("Variations  {count}"),
            Message::ItemVariations(i),
        ));
    }
    let mut col = ui::col().spacing(ui::GAP_ROW);
    col = col.add(ui::title(app.type_name(item.type_id)));
    col = col.add(actions);
    if let Some(ids) = app.ids
        && rufa_sim::place::Rack::of_slot(item.slot).is_some()
    {
        let info = game.info();
        let mut charges = ui::line().spacing(3).align_y(iced::Alignment::Center);
        let mut any = false;
        for group in rufa_sim::place::charge_groups(info, &ids, item.type_id) {
            for charge in game.catalog.charges_in_group(group) {
                if !rufa_sim::place::accepts_charge(info, &ids, item.type_id, charge.id) {
                    continue;
                }
                any = true;
                let loaded = item.charge.as_ref().is_some_and(|c| c.type_id == charge.id);
                charges = charges.add(
                    button(text(&charge.name).size(ui::SMALL))
                        .padding(ui::pill_tight(7.0))
                        .style(theme::chip(loaded))
                        .on_press(Message::LoadCharge(i, Some(charge.id))),
                );
            }
        }
        if any {
            charges = charges.add(
                button(text("none").size(ui::SMALL))
                    .padding(ui::pill_tight(7.0))
                    .style(theme::chip(item.charge.is_none()))
                    .on_press(Message::LoadCharge(i, None)),
            );
            col = col.add(ui::label("CHARGE"));
            col = col.add(charges.wrap());
        }
    }
    if app.ids.is_some() {
        col = col.add(stats::mutation_controls(app, game, doc, i));
        col = col.add(stats::toggle_controls(game, doc, i));
    }
    col = col.add(ui::rule());
    col = col.add(attributes_narrow(game, doc, i));
    col.boxed()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label(unit_id: i32, unit: &str) -> AttrLabel {
        AttrLabel {
            name: String::new(),
            display_name: String::new(),
            unit: unit.to_string(),
            unit_id,
            published: true,
            high_is_good: true,
        }
    }

    #[test]
    fn a_change_is_judged_by_what_the_attribute_wants() {
        assert_eq!(Change::of(30.0, 30.0, true), Change::Same);
        assert_eq!(Change::of(1.2, 1.1, true), Change::Better);
        assert_eq!(Change::of(25.0, 30.0, false), Change::Better);
        assert_eq!(Change::of(35.0, 30.0, false), Change::Worse);
    }

    #[test]
    fn a_value_takes_the_form_of_its_unit() {
        let Some(dir) = std::env::var_os("RUFA_DATA_DIR") else {
            return;
        };
        let game = Game::load(std::path::Path::new(&dir)).unwrap();
        let shown = |unit_id, unit, value| shown(game, &label(unit_id, unit), value);
        assert_eq!(shown(106, "tf", 30.0), "30 tf");
        assert_eq!(shown(unit::MULTIPLIER, "x", 1.1), "1.1x");
        assert_eq!(shown(unit::INVERSE_MODIFIER_PERCENT, "%", 0.895), "10.5%");
        assert_eq!(shown(unit::INVERSE_ABSOLUTE_PERCENT, "%", 0.8), "20%");
        assert_eq!(shown(unit::MODIFIER_PERCENT, "%", 1.25), "+25%");
        assert_eq!(shown(unit::MODIFIER_PERCENT, "%", 0.9), "-10%");
        assert_eq!(shown(unit::PERCENT, "%", 25.0), "25%");
        assert_eq!(shown(unit::MODIFIER_RELATIVE_PERCENT, "%", 10.0), "+10%");
        assert_eq!(shown(unit::MODIFIER_RELATIVE_PERCENT, "%", -10.0), "-10%");
        assert_eq!(shown(unit::BONUS, "+", 5.0), "+5");
        assert_eq!(shown(unit::BONUS, "+", -5.0), "-5");
        assert_eq!(shown(unit::BONUS, "+", 0.0), "0");
        assert_eq!(shown(unit::LEVEL, "Level", 2.0), "2");
        assert_eq!(shown(unit::BOOLEAN, "", 1.0), "Yes");
        assert_eq!(shown(unit::MILLISECONDS, "s", 5000.0), "5.0s");
    }
}
