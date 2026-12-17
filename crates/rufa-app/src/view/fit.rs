use iced::widget::Widget;
use iced::widget::responsive;
use iced::widget::{
    button, column, container, image, mouse_area, pick_list, pin, row, space, stack, text,
    text_input, tooltip,
};
use iced::{Color, Length};
use rufa_data::icons::Kind;
use rufa_sim::drones;
use rufa_sim::place::{Placement, Rack};
use rufa_sim::projection::Projected;
use rufa_sim::{Slot, State};

use crate::fmt;
use crate::theme;
use crate::ui::Add;
use crate::ui::{self, El};
use crate::{App, Doc, EnvChoice, Message};

pub fn view(app: &App) -> El<'_> {
    let mut tabs = ui::line().spacing(2).align_y(iced::Alignment::Center);
    for (i, doc) in app.docs.iter().enumerate() {
        let active = i == app.active;
        let lit = active || app.hovered_tab == Some(i);
        let icon: El<'_> = match app.icon(Kind::Icon, doc.doc.fit.ship.type_id) {
            Some(handle) => image(handle).width(14).height(14).boxed(),
            None => space().width(0).boxed(),
        };
        let mut label = row![
            icon,
            text(ui::clip(&app.fit_title(doc), 28))
                .size(ui::BODY)
                .font(theme::UI_MEDIUM)
                .wrapping(text::Wrapping::None),
        ]
        .spacing(ui::GAP)
        .align_y(iced::Alignment::Center);
        if doc.dirty {
            label = label.add(text("•").size(ui::BODY).color(theme::ACCENT));
        }
        let close =
            button(
                text("×")
                    .size(ui::SMALL)
                    .color(if lit { theme::TEXT } else { theme::FAINT }),
            )
            .padding(ui::pill(ui::GAP))
            .style(theme::ghost)
            .on_press(Message::CloseTab(i));
        tabs = tabs.add(
            mouse_area(
                container(
                    row![
                        button(label)
                            .padding(ui::field(4.0, 8.0))
                            .style(theme::tab(active))
                            .on_press(Message::SelectTab(i)),
                        close,
                    ]
                    .align_y(iced::Alignment::Center),
                )
                .style(theme::tab_shell(active, lit)),
            )
            .on_middle_press(Message::CloseTab(i))
            .on_enter(Message::HoverTab(Some(i)))
            .on_exit(Message::HoverTab(None)),
        );
    }
    let body: El<'_> = match app.docs.get(app.active) {
        Some(doc) => responsive(move |size| {
            let list = mouse_area(ui::scroll(slots(app, doc, size.width)).height(Length::Fill))
                .on_move(Message::CursorMoved)
                .on_release(Message::DragEnd);
            let mut layers: Vec<El<'_>> = vec![list.boxed()];
            if let Some((i, at)) = app.menu
                && i < doc.doc.fit.items.len()
            {
                let width = MENU_WIDTH.min(size.width - 16.0);
                let x = at.x.min((size.width - width - 8.0).max(0.0));
                let room = if Rack::of_slot(doc.doc.fit.items[i].slot).is_some() {
                    MENU_ROOM
                } else {
                    MENU_ROOM_SHORT
                };
                let y = at.y.min((size.height - room).max(0.0));
                layers.push(
                    mouse_area(space().width(Length::Fill).height(Length::Fill))
                        .on_press(Message::CloseMenu)
                        .on_right_press(Message::CloseMenu)
                        .boxed(),
                );
                let max_height = (size.height - y - 8.0).max(120.0);
                layers.push(
                    pin(container(context_menu(app, doc, i, width))
                        .height(Length::Shrink.max(max_height)))
                    .x(x)
                    .y(y)
                    .boxed(),
                );
            }
            if let Some(drag) = app.drag.filter(|drag| drag.moving)
                && let Some(item) = doc.doc.fit.items.get(drag.item)
            {
                layers.push(
                    pin(container(
                        text(app.type_name(item.type_id))
                            .size(ui::SMALL)
                            .wrapping(text::Wrapping::None),
                    )
                    .padding([ui::GAP, ui::PAD])
                    .style(theme::tooltip))
                    .x(app.cursor.x + 14.0)
                    .y(app.cursor.y + 12.0)
                    .boxed(),
                );
            }
            stack(layers)
                .width(Length::Fill)
                .height(Length::Fill)
                .boxed()
        })
        .boxed(),
        None => container(
            column![
                text("No fit open")
                    .font(theme::UI_SEMI)
                    .size(ui::TITLE)
                    .color(theme::TEXT_SECONDARY),
                ui::muted("Pick a hull on the Ships tab, or paste an EFT or DNA fit with Ctrl+V."),
            ]
            .spacing(ui::GAP_ROW)
            .align_x(iced::Alignment::Center),
        )
        .center(Length::Fill)
        .boxed(),
    };
    if app.docs.is_empty() {
        return body;
    }
    let strip = container(ui::scroll_x(tabs))
        .padding(ui::TIGHT)
        .width(Length::Fill)
        .style(theme::rounded(theme::SUNKEN, 6.0));
    column![strip, body]
        .spacing(ui::GAP_ROW)
        .height(Length::Fill)
        .boxed()
}

fn hull_card<'a>(app: &'a App, doc: &'a Doc, width: f32) -> El<'a> {
    let compact = width < 700.0;
    let inner = (width - 28.0).max(120.0);
    let fit = &doc.doc.fit;
    let group = app
        .game
        .as_ref()
        .ok()
        .and_then(|g| {
            g.sde
                .get_type(fit.ship.type_id)
                .map(|t| g.catalog.group_name(t.group_id()).to_string())
        })
        .unwrap_or_default();
    let picture: El<'a> = match app.icon(Kind::Render, fit.ship.type_id) {
        Some(handle) => image(handle).width(48).height(48).boxed(),
        None => container(space().width(48).height(48))
            .style(theme::rounded(theme::SUNKEN, 6.0))
            .boxed(),
    };
    let r = &doc.doc.stats.resources;
    let tiles: [(&str, f64, f64); 2] = [
        ("CPU", r.cpu_used, r.cpu_total),
        ("PG", r.power_used, r.power_total),
    ];
    let count = tiles.len() as f32;
    let gaps = ui::GAP_ROW * (count - 1.0);
    let block = if compact {
        inner
    } else {
        (count * 84.0 + gaps).min(inner * 0.5)
    };
    let tile_width = ((block - gaps) / count).max(44.0);
    let mut gauges = ui::line().spacing(ui::GAP_ROW);
    for (name, used, total) in tiles {
        gauges = gauges.add(gauge_tile(name, used, total, tile_width));
    }

    let name = container(
        column![
            ui::title(app.type_name(fit.ship.type_id)).wrapping(text::Wrapping::None),
            ui::muted(group).wrapping(text::Wrapping::None),
        ]
        .spacing(2),
    )
    .clip(true)
    .width(Length::Fill);
    let head: El<'a> = if compact {
        column![
            row![picture, name]
                .spacing(ui::PAD)
                .align_y(iced::Alignment::Center),
            gauges,
        ]
        .spacing(ui::GAP_ROW)
        .boxed()
    } else {
        row![picture, name, gauges]
            .spacing(ui::PAD)
            .align_y(iced::Alignment::Center)
            .boxed()
    };

    container(column![head, ui::rule(), summary(app, doc)].spacing(ui::GAP_ROW))
        .padding(ui::PAD)
        .width(Length::Fill)
        .style(theme::card)
        .boxed()
}

fn gauge_tile<'a>(name: &'a str, used: f64, total: f64, width: f32) -> El<'a> {
    let fraction = if total > 0.0 {
        (used / total) as f32
    } else {
        0.0
    };
    column![
        container(
            row![
                ui::label(name),
                text(format!("{}%", fmt::num(f64::from(fraction) * 100.0, 0)))
                    .size(ui::MICRO)
                    .font(theme::UI_MEDIUM)
                    .color(ui::gauge_text_color(fraction))
                    .wrapping(text::Wrapping::None),
            ]
            .spacing(ui::GAP)
            .align_y(iced::Alignment::Center)
        )
        .clip(true)
        .width(Length::Fill),
        ui::bar(fraction, ui::gauge_color(fraction), 3.0),
    ]
    .spacing(2)
    .width(width)
    .boxed()
}

fn summary<'a>(app: &'a App, doc: &'a Doc) -> El<'a> {
    let s = &doc.doc.stats;
    let cap = &s.capacitor;
    let (cap_shown, cap_color) = if cap.stable_pct > 0.0 {
        (
            format!("stable {:.0}%", cap.stable_pct),
            theme::SUCCESS_TEXT,
        )
    } else {
        (fmt::seconds(cap.depletes_in), theme::WARNING_TEXT)
    };
    let dps = s.offense.dps;
    let mut line = row![
        figure("DPS", fmt::num(dps, 1), theme::TEXT),
        figure("EHP", fmt::num(s.defense.ehp, 0), theme::TEXT),
        figure(
            "SPEED",
            format!("{} m/s", fmt::num(s.navigation.max_velocity, 0)),
            theme::TEXT
        ),
        figure("CAP", cap_shown, cap_color),
    ]
    .spacing(ui::PAD);
    if let Some(price) = app.fit_price(doc) {
        line = line.add(figure(
            "FIT",
            format!("{} ISK", fmt::short(price.hull)),
            theme::TEXT_SECONDARY,
        ));
        if price.head > 0.0 {
            line = line.add(figure(
                "HEAD",
                format!("{} ISK", fmt::short(price.head)),
                theme::TEXT_SECONDARY,
            ));
        }
    }
    line.wrap().boxed()
}

fn figure<'a>(name: &'a str, shown: String, color: Color) -> El<'a> {
    row![
        ui::label(name),
        text(shown)
            .size(ui::SMALL)
            .font(theme::UI_MEDIUM)
            .color(color)
            .wrapping(text::Wrapping::None),
    ]
    .spacing(ui::GAP)
    .align_y(iced::Alignment::Center)
    .boxed()
}

fn rail_color(rack: Rack) -> Color {
    match rack {
        Rack::High => theme::RAIL_HIGH,
        Rack::Medium => theme::RAIL_MEDIUM,
        Rack::Low => theme::RAIL_LOW,
        Rack::Rig => theme::RAIL_RIG,
        Rack::Subsystem => theme::RAIL_SUBSYSTEM,
        Rack::Service => theme::RAIL_SERVICE,
    }
}

fn rack_header<'a>(name: String, used: usize, count: u8, over: bool) -> El<'a> {
    let counter_color = if over {
        theme::DANGER_TEXT
    } else {
        theme::MUTED
    };
    container(
        row![
            ui::eyebrow(&name).width(Length::Fill),
            text(format!("{used}/{count}"))
                .font(theme::LABEL)
                .size(ui::LABEL)
                .color(counter_color),
        ]
        .align_y(iced::Alignment::Center),
    )
    .padding(iced::Padding {
        top: 8.0,
        right: 6.0,
        bottom: 2.0,
        left: 2.0,
    })
    .width(Length::Fill)
    .boxed()
}

fn empty_row<'a>(label: String, rail: Color, rack: Option<Rack>) -> El<'a> {
    let line = container(
        row![
            container(space().width(3).height(Length::Fill)).style(theme::rounded(rail, 1.0)),
            text(label).size(ui::SMALL).color(theme::FAINT),
        ]
        .spacing(ui::GAP_ROW)
        .align_y(iced::Alignment::Center),
    )
    .height(ui::ROW)
    .padding([0.0, ui::GAP])
    .width(Length::Fill);
    // An empty slot is the shortest way to ask for a module that fits it.
    match rack {
        Some(rack) => mouse_area(line)
            .on_press(Message::PickForRack(Some(rack)))
            .boxed(),
        None => line.boxed(),
    }
}

type SlotFilter = fn(Slot) -> bool;

const MENU_WIDTH: f32 = 320.0;
/// Height kept free below the top edge of a module menu.
const MENU_ROOM: f32 = 360.0;
/// The same for a menu without charges and variations.
const MENU_ROOM_SHORT: f32 = 200.0;

/// What `price_cell` reserves, row spacing included.
const PRICE_WIDTH: f32 = 90.0;
/// A module name narrower than this says nothing, so other columns give way.
/// A full name such as 800mm Repeating Cannon II takes 195 pixels.
const NAME_MIN: f32 = 200.0;
/// Between two readings on one info line.
const INFO_SEP: &str = "  \u{b7}  ";

fn name_space(width: f32, fixed: f32) -> f32 {
    (width - fixed).clamp(40.0, 420.0)
}

/// The name matters most, so it keeps a floor and the info column takes only
/// what is genuinely spare. Under 40 pixels the column goes away instead.
fn info_column(longest: f32, width: f32, fixed: f32) -> f32 {
    if longest <= 0.0 {
        return 0.0;
    }
    let spare = width - fixed - NAME_MIN;
    let room = (longest + 8.0).min(220.0).min(spare.max(0.0));
    if room < 40.0 { 0.0 } else { room }
}

fn slots<'a>(app: &'a App, doc: &'a Doc, width: f32) -> El<'a> {
    let compact = width < 700.0;
    let fit = &doc.doc.fit;
    // The charge column takes what the longest loaded charge needs and no more,
    // so a short name like EMP S leaves the rest to the module names.
    let longest_charge = fit
        .items
        .iter()
        .filter(|item| Rack::of_slot(item.slot).is_some())
        .filter_map(|item| item.charge.as_ref())
        .map(|c| ui::width(app.type_name(c.type_id), ui::SMALL))
        .fold(0.0f32, f32::max);
    let charge_width = if longest_charge <= 0.0 {
        0.0
    } else {
        (longest_charge + 20.0).clamp(40.0, if compact { 90.0 } else { 140.0 })
    };
    let longest_info = fit
        .items
        .iter()
        .enumerate()
        .filter(|(_, item)| Rack::of_slot(item.slot).is_some())
        .map(|(i, _)| ui::width(&item_info(app, doc, i).join(INFO_SEP), ui::SMALL))
        .fold(0.0f32, f32::max);
    let fixed = 123.0 + PRICE_WIDTH + charge_width;
    let info_width = info_column(longest_info, width, fixed);
    let module_names = name_space(width, fixed + info_width);
    let layout = &doc.doc.layout;
    let mut col = ui::col().spacing(1).padding(iced::Padding {
        top: 0.0,
        right: 12.0,
        bottom: 0.0,
        left: 0.0,
    });
    col = col.add(hull_card(app, doc, width));

    if let Ok(game) = &app.game
        && let Some(ty) = game.sde.get_type(fit.ship.type_id)
        && let Some(modes) = ty.mode_type_ids()
        && !modes.is_empty()
    {
        let mut line = row![ui::label("MODE")]
            .spacing(ui::GAP)
            .align_y(iced::Alignment::Center);
        for mode in modes {
            let name = app
                .type_name(mode)
                .rsplit(' ')
                .nth(1)
                .unwrap_or("")
                .to_string();
            line = line.add(
                button(text(name).size(ui::SMALL))
                    .padding(ui::pill(8.0))
                    .style(theme::chip(fit.ship.mode == Some(mode)))
                    .on_press(Message::SetMode(Some(mode))),
            );
        }
        col = col.add(container(line).padding([ui::GAP, ui::TIGHT]));
    }

    for rack in Rack::ALL {
        let count = layout.count(rack);
        let used = fit
            .items
            .iter()
            .filter(|it| Rack::of_slot(it.slot).is_some_and(|(r, _)| r == rack))
            .count();
        if count == 0 && used == 0 {
            continue;
        }
        col = col.add(rack_header(
            rack.label().to_string(),
            used,
            count,
            used > count as usize,
        ));
        for index in 0..count.max(used as u8) {
            let slot = rack.slot(index);
            match fit.items.iter().position(|it| it.slot == slot) {
                Some(i) => {
                    col = col.add(item_row(
                        app,
                        doc,
                        i,
                        rail_color(rack),
                        module_names,
                        charge_width,
                        info_width,
                    ))
                }
                None => {
                    col = col.add(empty_row(
                        format!("{} slot", rack.label()),
                        rail_color(rack),
                        Some(rack),
                    ))
                }
            }
        }
    }

    if let Some(section) = drone_section(app, doc, compact, width) {
        col = col.add(section);
    }

    let sections: [(&str, SlotFilter, Color); 4] = [
        (
            "Fighters",
            |s| matches!(s, Slot::FighterTube(_) | Slot::FighterBay),
            theme::RAIL_SERVICE,
        ),
        (
            "Implants",
            |s| matches!(s, Slot::Implant(_)),
            theme::RAIL_SUBSYSTEM,
        ),
        (
            "Boosters",
            |s| matches!(s, Slot::Booster(_)),
            theme::RAIL_SUBSYSTEM,
        ),
        ("Cargo", |s| s == Slot::Cargo, theme::RAIL_SERVICE),
    ];
    let dragged = app
        .drag
        .filter(|drag| drag.moving)
        .and_then(|drag| app.worn_from_cargo(drag.item));
    for (label, matches, rail) in sections {
        let indexes: Vec<usize> = fit
            .items
            .iter()
            .enumerate()
            .filter(|(_, it)| matches(it.slot))
            .map(|(i, _)| i)
            .collect();
        let target = matches!(
            (label, dragged),
            ("Implants", Some(Placement::Implant(_))) | ("Boosters", Some(Placement::Booster(_)))
        );
        if indexes.is_empty() && !target {
            continue;
        }
        let mut part = ui::col().spacing(1);
        part = part.add(container(ui::eyebrow(label)).padding(iced::Padding {
            top: 8.0,
            right: 6.0,
            bottom: 2.0,
            left: 2.0,
        }));
        for i in indexes {
            part = part.add(item_row(
                app,
                doc,
                i,
                rail,
                module_names,
                charge_width,
                info_width,
            ));
        }
        if target {
            part = part.add(drop_row(app));
            col = col.add(
                mouse_area(part)
                    .on_enter(Message::OverHead(true))
                    .on_exit(Message::OverHead(false)),
            );
        } else {
            col = col.add(part);
        }
    }

    col = col.add(implant_sets(app));
    col = col.add(projected(app, doc));
    col.boxed()
}

fn drone_section<'a>(app: &'a App, doc: &'a Doc, compact: bool, width: f32) -> Option<El<'a>> {
    let Ok(game) = &app.game else { return None };
    let ids = app.ids?;
    let types = drones::types(&doc.doc.fit);
    let load = drones::load(&ids, &doc.doc.calc);
    if types.is_empty() && load.bay_total <= 0.0 {
        return None;
    }
    let mut col = column![drone_header(load, compact)].spacing(1);
    if types.is_empty() {
        col = col.add(empty_row(
            "Drone bay".to_string(),
            theme::RAIL_SERVICE,
            None,
        ));
    }
    let longest_info = types
        .iter()
        .map(|type_id| ui::width(&drone_info(app, doc, *type_id).join(INFO_SEP), ui::SMALL))
        .fold(0.0f32, f32::max);
    let pips = f32::from(load.max_launched.clamp(1, 32) as u16) * 12.0;
    let fixed = 163.0 + PRICE_WIDTH + pips;
    let info_width = info_column(longest_info, width, fixed);
    let names = name_space(width, fixed + info_width);
    for type_id in types {
        let room = drones::room(game.info(), &ids, &doc.doc.calc, type_id);
        col = col.add(drone_row(app, doc, type_id, room, load, info_width, names));
    }
    Some(col.boxed())
}

fn drone_header<'a>(load: drones::Load, compact: bool) -> El<'a> {
    let pair = |used: f64, total: f64, unit: &str| {
        let color = if used > total {
            theme::DANGER_TEXT
        } else {
            theme::MUTED
        };
        text(format!(
            "{} / {}{unit}",
            fmt::num(used, 1),
            fmt::num(total, 1)
        ))
        .size(ui::MICRO)
        .font(theme::UI_MEDIUM)
        .color(color)
    };
    let launched_color = if load.launched > load.max_launched {
        theme::DANGER_TEXT
    } else {
        theme::TEXT_SECONDARY
    };
    let mut line = row![
        ui::eyebrow("Drones").width(Length::Fill),
        ui::label("IN SPACE"),
        text(format!("{} / {}", load.launched, load.max_launched))
            .size(ui::MICRO)
            .font(theme::UI_MEDIUM)
            .color(launched_color),
    ]
    .spacing(ui::GAP_ROW)
    .align_y(iced::Alignment::Center);
    if !compact {
        line = line.add(ui::label("BANDWIDTH"));
        line = line.add(pair(load.bandwidth_used, load.bandwidth_total, " Mbit"));
        line = line.add(ui::label("BAY"));
        line = line.add(pair(load.bay_used, load.bay_total, " m3"));
    }
    container(line)
        .padding(iced::Padding {
            top: 8.0,
            right: 6.0,
            bottom: 2.0,
            left: 2.0,
        })
        .width(Length::Fill)
        .boxed()
}

fn drone_pips<'a>(type_id: i32, stack: drones::Stack, room: drones::Room, cap: u32) -> El<'a> {
    let boxes = cap.max(stack.launched).clamp(1, 32);
    let mut line = ui::line().spacing(2);
    for count in 1..=boxes {
        let state = if count <= stack.launched {
            theme::Pip::Launched
        } else if count > stack.total() {
            theme::Pip::Missing
        } else if count <= stack.launched + room.launch {
            theme::Pip::Open
        } else {
            theme::Pip::Blocked
        };
        let mut pip = button(space().width(8).height(8))
            .padding(ui::TIGHT)
            .style(theme::pip(state));
        if matches!(state, theme::Pip::Launched | theme::Pip::Open) {
            let want = if count == stack.launched {
                count - 1
            } else {
                count
            };
            pip = pip.on_press(Message::DroneLaunched(type_id, want));
        }
        line = line.add(pip);
    }
    tooltip(
        line,
        container(
            text(format!(
                "{} of {} in space; click a box to launch that many",
                stack.launched,
                stack.total()
            ))
            .size(ui::SMALL),
        )
        .padding(ui::field(4.0, 8.0))
        .style(theme::tooltip),
    )
    .position(tooltip::Position::Left)
    .delay(std::time::Duration::from_millis(400))
    .boxed()
}

/// The readings of the first drone of the stack that is not offline.
fn drone_info(app: &App, doc: &Doc, type_id: i32) -> Vec<String> {
    let fit = &doc.doc.fit;
    drones::indexes(fit, type_id)
        .into_iter()
        .find(|i| fit.items[*i].state != rufa_sim::State::Offline)
        .map(|i| item_info(app, doc, i))
        .unwrap_or_default()
}

fn drone_row<'a>(
    app: &'a App,
    doc: &'a Doc,
    type_id: i32,
    room: drones::Room,
    load: drones::Load,
    info_width: f32,
    names: f32,
) -> El<'a> {
    let fit = &doc.doc.fit;
    let stack = drones::stack(fit, type_id);
    let indexes = drones::indexes(fit, type_id);
    let first = indexes.first().copied().unwrap_or(0);
    let selected = indexes.iter().any(|i| app.selected.contains(i));
    let icon: El<'a> = match app.icon(Kind::Icon, type_id) {
        Some(handle) => image(handle).width(18).height(18).boxed(),
        None => space().width(18).height(18).boxed(),
    };
    let rail = if stack.launched > 0 {
        theme::ACTIVE
    } else {
        theme::RAIL_SERVICE
    };
    let info = drone_info(app, doc, type_id);

    let mut line = row![
        container(space().width(3).height(Length::Fill)).style(theme::rounded(rail, 1.0)),
        icon,
        container(
            text(ui::clip_px(app.type_name(type_id), names, ui::BODY))
                .size(ui::BODY)
                .font(theme::UI_MEDIUM)
                .color(theme::TEXT)
                .wrapping(text::Wrapping::None)
        )
        .clip(true)
        .width(Length::Fill),
        drone_pips(type_id, stack, room, load.max_launched),
    ]
    .spacing(ui::GAP_ROW)
    .align_y(iced::Alignment::Center);

    if info_width > 0.0 {
        line = line.add(info_cell(info, info_width));
    }
    // The whole stack, launched and stowed alike.
    line = line.add(price_cell(
        app.prices
            .get(type_id)
            .map(|unit| unit * f64::from(stack.total())),
    ));

    line = line.add(
        text(format!("x{}", stack.total()))
            .size(ui::SMALL)
            .color(theme::TEXT_SECONDARY)
            .wrapping(text::Wrapping::None),
    );
    line = line.add(step(
        "−",
        (stack.total() > 0).then(|| Message::DroneCarried(type_id, stack.total() - 1)),
    ));
    line = line.add(step(
        "+",
        (room.bay > 0).then(|| Message::DroneCarried(type_id, stack.total() + 1)),
    ));
    line = line.add(
        button(text("×").size(ui::SMALL))
            .padding(ui::pill_tight(ui::GAP))
            .style(theme::ghost)
            .on_press(Message::DroneCarried(type_id, 0)),
    );

    mouse_area(
        container(line)
            .padding([0.0, ui::GAP])
            .height(ui::ROW)
            .align_y(iced::Alignment::Center)
            .style(theme::row(selected, app.hovered_item == Some(first)))
            .width(Length::Fill),
    )
    .on_press(Message::SelectItem(Some(first)))
    .on_right_press(Message::OpenMenu(first))
    .on_enter(Message::HoverItem(Some(first)))
    .on_exit(Message::HoverItem(None))
    .boxed()
}

/// What the line costs, right under the numbers it belongs to. Blank when no
/// price is cached, since zero would be a claim.
fn price_cell<'a>(price: Option<f64>) -> El<'a> {
    let shown = match price {
        Some(v) => format!("{} ISK", fmt::short(v)),
        None => String::new(),
    };
    container(
        text(shown)
            .size(ui::SMALL)
            .color(theme::MUTED)
            .wrapping(text::Wrapping::None),
    )
    .clip(true)
    .width(Length::Fixed(PRICE_WIDTH - ui::GAP_ROW))
    .align_x(iced::alignment::Horizontal::Right)
    .boxed()
}

fn info_cell<'a>(parts: Vec<String>, width: f32) -> El<'a> {
    let mut shown = String::new();
    for part in parts {
        let next = if shown.is_empty() {
            part
        } else {
            format!("{shown}{INFO_SEP}{part}")
        };
        if ui::width(&next, ui::SMALL) > width {
            break;
        }
        shown = next;
    }
    container(
        text(ui::clip_px(&shown, width, ui::SMALL))
            .size(ui::SMALL)
            .color(theme::MUTED)
            .wrapping(text::Wrapping::None)
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Right),
    )
    .clip(true)
    .width(width)
    .boxed()
}

fn step<'a>(glyph: &'static str, msg: Option<Message>) -> El<'a> {
    let color = if msg.is_some() {
        theme::TEXT_SECONDARY
    } else {
        theme::DISABLED
    };
    let mut b = button(text(glyph).size(ui::SMALL).color(color))
        .padding(ui::pill_tight(ui::GAP))
        .style(theme::ghost);
    if let Some(msg) = msg {
        b = b.on_press(msg);
    }
    b.boxed()
}

/// A strip above the status bar: the count and the first problem, with the
/// whole list one click away. Absent when the fit is legal.
pub fn violations<'a>(app: &'a App) -> El<'a> {
    let Some(doc) = app.docs.get(app.active) else {
        return space().height(0).boxed();
    };
    let list = doc.doc.calc.violations.as_deref().unwrap_or(&[]);
    let Some(first) = list.first() else {
        return space().height(0).boxed();
    };
    let count = if list.len() == 1 {
        "1 problem".to_string()
    } else {
        format!("{} problems", list.len())
    };
    let head = row![
        text("\u{25b2}").size(ui::SMALL).color(theme::DANGER_TEXT),
        text(count)
            .font(theme::UI_MEDIUM)
            .size(ui::SMALL)
            .color(theme::DANGER_TEXT)
            .wrapping(text::Wrapping::None),
        text(app.describe_violation(first))
            .size(ui::SMALL)
            .color(theme::DANGER_TEXT)
            .width(Length::Fill)
            .wrapping(text::Wrapping::None),
        text(if app.violations_open {
            "\u{25b4}"
        } else {
            "\u{25be}"
        })
        .size(ui::SMALL)
        .color(theme::DANGER_TEXT),
    ]
    .spacing(ui::GAP_ROW)
    .align_y(iced::Alignment::Center);
    let mut body = column![
        button(head)
            .padding(0)
            .style(theme::bare)
            .on_press(Message::ToggleViolations)
    ]
    .spacing(2);
    if app.violations_open {
        for v in list.iter().skip(1) {
            body = body.add(
                row![
                    space().width(ui::SMALL),
                    text(app.describe_violation(v))
                        .size(ui::SMALL)
                        .color(theme::DANGER_TEXT),
                ]
                .spacing(ui::GAP_ROW),
            );
        }
    }
    container(body)
        .padding([ui::GAP, ui::PAD])
        .width(Length::Fill)
        .style(theme::banner(theme::DANGER_FILL, theme::DANGER_LINE))
        .boxed()
}

fn implant_sets(app: &App) -> El<'_> {
    let mut line = row![
        ui::label("IMPLANT SETS"),
        button(text("save current").size(ui::SMALL))
            .padding(ui::pill(8.0))
            .style(theme::ghost)
            .on_press(Message::SaveImplantSet),
    ]
    .spacing(ui::GAP)
    .align_y(iced::Alignment::Center);
    for (i, set) in app.implant_sets.iter().enumerate() {
        line = line.add(
            row![
                button(text(&set.name).size(ui::SMALL))
                    .padding(ui::pill(8.0))
                    .style(theme::chip(false))
                    .on_press(Message::ApplyImplantSet(i)),
                button(text("×").size(ui::SMALL))
                    .padding(ui::pill_tight(ui::GAP))
                    .style(theme::ghost)
                    .on_press(Message::DeleteImplantSet(i)),
            ]
            .align_y(iced::Alignment::Center),
        );
    }
    container(line.wrap()).padding([ui::PAD, ui::TIGHT]).boxed()
}

fn projected<'a>(app: &'a App, doc: &'a Doc) -> El<'a> {
    let mut col = column![container(ui::eyebrow("Projected")).padding(iced::Padding {
        top: 8.0,
        right: 6.0,
        bottom: 2.0,
        left: 2.0
    })]
    .spacing(2);
    if let Ok(game) = &app.game {
        let mut options = vec![EnvChoice {
            id: 0,
            name: "No environment".to_string(),
        }];
        options.extend(game.catalog.environments().iter().map(|e| EnvChoice {
            id: e.id,
            name: e.name.clone(),
        }));
        let selected = doc
            .doc
            .projections
            .iter()
            .find_map(|p| match p {
                Projected::Beacon(id) => options.iter().find(|o| o.id == *id).cloned(),
                _ => None,
            })
            .unwrap_or_else(|| options[0].clone());
        col = col.add(
            container(
                pick_list(Some(selected), options, ToString::to_string)
                    .on_select(Message::Environment)
                    .text_size(ui::SMALL)
                    .padding(ui::field(4.0, 8.0))
                    .style(theme::picker),
            )
            .padding(ui::TIGHT),
        );
    }
    let mut tabs = row![ui::label("PROJECT FIT")]
        .spacing(ui::GAP)
        .align_y(iced::Alignment::Center);
    let mut any_tab = false;
    for (i, other) in app.docs.iter().enumerate() {
        if i == app.active {
            continue;
        }
        any_tab = true;
        tabs = tabs.add(
            button(text(app.fit_title(other)).size(ui::SMALL))
                .padding(ui::pill(8.0))
                .style(theme::chip(false))
                .on_press(Message::ProjectFit(i)),
        );
    }
    if any_tab {
        col = col.add(container(tabs.wrap()).padding(ui::TIGHT));
    }
    for (i, p) in doc.doc.projections.iter().enumerate() {
        if matches!(p, Projected::Beacon(_)) {
            continue;
        }
        col = col.add(
            container(
                row![
                    container(ui::body(app.projection_label(p)).wrapping(text::Wrapping::None))
                        .clip(true)
                        .width(Length::Fill),
                    button(text("×").size(ui::SMALL))
                        .padding(ui::pill_tight(ui::GAP))
                        .style(theme::ghost)
                        .on_press(Message::RemoveProjection(i)),
                ]
                .align_y(iced::Alignment::Center),
            )
            .height(ui::ROW)
            .padding([0.0, ui::GAP_ROW]),
        );
    }
    col.boxed()
}

fn item_info(app: &App, doc: &Doc, i: usize) -> Vec<String> {
    let (Some(ids), Some(result)) = (app.ids, doc.doc.calc.items.get(i)) else {
        return Vec::new();
    };
    let get = |id: i32| {
        result
            .attributes
            .get(&id)
            .map(|a| a.value)
            .filter(|v| *v != 0.0)
    };
    let mut parts = Vec::new();
    if let Some(range) = get(ids.max_range) {
        match get(ids.falloff) {
            Some(falloff) => parts.push(format!(
                "{} + {}",
                fmt::distance(range),
                fmt::distance(falloff)
            )),
            None => parts.push(fmt::distance(range)),
        }
    }
    if let Some(dps) = get(ids.dps) {
        parts.push(format!("{} dps", fmt::num(dps, 1)));
    }
    if let Some(cycle) = get(ids.cycle_time) {
        parts.push(format!("{}s", fmt::num(cycle / 1000.0, 1)));
    }
    if let Some(cap) = get(ids.capacitor_need) {
        parts.push(format!("{} GJ", fmt::num(cap, 1)));
    }
    parts
}

/// The landing strip a dragged implant or booster is dropped on.
fn drop_row<'a>(app: &App) -> El<'a> {
    let hint = if app.modifiers.control() {
        "Drop to use, the cargo keeps its copy"
    } else {
        "Drop to use  \u{b7}  hold Ctrl to keep it in cargo"
    };
    container(
        text(hint)
            .size(ui::SMALL)
            .color(if app.over_head {
                theme::TEXT
            } else {
                theme::TEXT_SECONDARY
            })
            .wrapping(text::Wrapping::None),
    )
    .clip(true)
    .height(ui::ROW)
    .padding([0.0, ui::PAD])
    .align_y(iced::Alignment::Center)
    .width(Length::Fill)
    .style(theme::drop_zone(app.over_head))
    .boxed()
}

fn item_row<'a>(
    app: &'a App,
    doc: &'a Doc,
    i: usize,
    rail: Color,
    names: f32,
    charge_width: f32,
    info_width: f32,
) -> El<'a> {
    let item = &doc.doc.fit.items[i];
    let result = doc.doc.calc.items.get(i);
    let state = result.map(|r| r.state).unwrap_or(item.state);
    // A drone or a cargo row carries its own count field, so the name says it
    // only where no field follows.
    let counted = item.slot == Slot::DroneBay || item.slot == Slot::Cargo;
    let mut name = app.type_name(item.type_id).to_string();
    if item.quantity > 1 && !counted {
        name = format!("{name}  ×{}", item.quantity);
    }
    let charge = item
        .charge
        .as_ref()
        .map(|c| app.type_name(c.type_id).to_string())
        .unwrap_or_default();
    let selected = app.selected_item == Some(i);
    let rail_shown = if state == State::Overload {
        theme::OVERLOAD
    } else {
        rail
    };

    // Cargo carries no state. An implant or a booster works the moment it is
    // plugged in, and the engine applies it whatever the state says, so a
    // control there would lie about what the numbers do.
    let glyph: El<'a> = if item.slot == Slot::Cargo {
        space().width(18).boxed()
    } else if matches!(item.slot, Slot::Implant(_) | Slot::Booster(_)) {
        container(ui::state_glyph(State::Online))
            .padding([0.0, ui::TIGHT])
            .boxed()
    } else {
        tooltip(
            mouse_area(container(ui::state_glyph(state)).padding([0.0, ui::TIGHT]))
                .on_press(Message::CycleState(i))
                .on_right_press(Message::ToggleOverload(i))
                .on_middle_press(Message::ToggleOffline(i)),
            container(
                text(format!(
                    "{}  ·  click: online / active, right: overheat, middle: offline",
                    state_name(state)
                ))
                .size(ui::SMALL),
            )
            .padding(ui::field(4.0, 8.0))
            .style(theme::tooltip),
        )
        .position(tooltip::Position::Right)
        .delay(std::time::Duration::from_millis(400))
        .boxed()
    };

    let icon: El<'a> = match app.icon(Kind::Icon, item.type_id) {
        Some(handle) => image(handle)
            .width(18)
            .height(18)
            .border_radius(3.0)
            .boxed(),
        None => space().width(18).height(18).boxed(),
    };
    let name_cell: El<'a> = container(
        text(ui::clip_px(&name, names, ui::BODY))
            .size(ui::BODY)
            .font(theme::UI_MEDIUM)
            .color(theme::TEXT)
            .wrapping(text::Wrapping::None),
    )
    .clip(true)
    .width(Length::Fill)
    .boxed();
    let name_cell: El<'a> = if app.worn_from_cargo(i).is_some() {
        mouse_area(name_cell)
            .on_press(Message::PickUp(i))
            .interaction(iced::mouse::Interaction::Grab)
            .boxed()
    } else {
        name_cell
    };
    let mut line = row![
        container(space().width(3).height(Length::Fill)).style(theme::rounded(rail_shown, 1.0)),
        glyph,
        icon,
        name_cell,
        charge_cell(
            i,
            charge,
            charge_width,
            item.charge
                .as_ref()
                .and_then(|c| app.icon(Kind::Icon, c.type_id)),
        ),
        info_cell(
            if info_width > 0.0 {
                item_info(app, doc, i)
            } else {
                Vec::new()
            },
            info_width,
        ),
        price_cell(app.item_price(item)),
    ]
    .spacing(ui::GAP_ROW)
    .align_y(iced::Alignment::Center);

    if counted {
        let shown = match &app.quantity_edit {
            Some((at, text)) if *at == i => text.clone(),
            _ => item.quantity.to_string(),
        };
        line = line.add(
            button(text("−").size(ui::SMALL))
                .padding(ui::pill_tight(ui::GAP))
                .style(theme::ghost)
                .on_press(Message::Quantity(i, item.quantity.saturating_sub(1))),
        );
        line = line.add(
            text_input("", shown)
                .on_input(move |s| Message::QuantityInput(i, s))
                .on_submit(Message::QuantityDone)
                .size(ui::SMALL)
                .padding(ui::field(1.0, 4.0))
                .width(48)
                .align_x(iced::alignment::Horizontal::Right)
                .style(theme::input),
        );
        line = line.add(
            button(text("+").size(ui::SMALL))
                .padding(ui::pill_tight(ui::GAP))
                .style(theme::ghost)
                .on_press(Message::Quantity(i, item.quantity + 1)),
        );
    }
    // The remove button shows under the cursor. Its space stays reserved, so a
    // row never shifts as the pointer passes over it.
    let hovered = app.hovered_item == Some(i) || selected;
    let remove: El<'a> = if hovered {
        button(text("×").size(ui::SMALL))
            .padding(ui::pill_tight(ui::GAP))
            .style(theme::ghost)
            .on_press(Message::RemoveItem(i))
            .boxed()
    } else {
        space().width(19).boxed()
    };
    line = line.add(remove);

    mouse_area(
        container(line)
            .padding([0.0, ui::GAP])
            .height(ui::ROW)
            .align_y(iced::Alignment::Center)
            .style(theme::row(
                selected || app.selected.contains(&i),
                app.hovered_item == Some(i),
            ))
            .width(Length::Fill),
    )
    .on_press(Message::SelectItem(Some(i)))
    .on_right_press(Message::OpenMenu(i))
    .on_enter(Message::HoverItem(Some(i)))
    .on_exit(Message::HoverItem(None))
    .boxed()
}

fn context_menu<'a>(app: &'a App, doc: &'a Doc, i: usize, width: f32) -> El<'a> {
    let item = &doc.doc.fit.items[i];
    let name = app.type_name(item.type_id).to_string();
    let count = app.selected.len().max(1);
    let title = if count > 1 {
        format!("{count} items selected")
    } else {
        name.clone()
    };
    let chip = |label: String, on: bool, msg: Message| {
        button(text(label).size(ui::SMALL))
            .padding(ui::pill_tight(7.0))
            .style(theme::chip(on))
            .on_press(msg)
    };
    let entry = |label: String, msg: Message| {
        button(
            text(label)
                .size(ui::BODY)
                .width(Length::Fill)
                .wrapping(text::Wrapping::None),
        )
        .padding(ui::pill(ui::PAD))
        .width(Length::Fill)
        .style(theme::menu_item(false))
        .on_press(msg)
    };
    let is_module = Rack::of_slot(item.slot).is_some();
    let is_drone = item.slot == Slot::DroneBay;
    let has_state =
        !is_drone && !matches!(item.slot, Slot::Cargo | Slot::Implant(_) | Slot::Booster(_));

    let mut head = row![
        container(
            text(title)
                .size(ui::BODY)
                .font(theme::UI_MEDIUM)
                .color(theme::TEXT)
                .wrapping(text::Wrapping::None),
        )
        .clip(true)
        .width(Length::Fill),
    ]
    .spacing(ui::GAP_ROW)
    .align_y(iced::Alignment::Center);
    if count == 1
        && let Some(price) = app.item_price(item)
    {
        head = head.add(
            text(format!("{} ISK", fmt::short(price)))
                .size(ui::SMALL)
                .color(theme::MUTED)
                .wrapping(text::Wrapping::None),
        );
    }
    let mut col = ui::col().spacing(ui::GAP);
    col = col.add(container(head).padding([ui::TIGHT, ui::PAD]));

    if has_state {
        let max = doc
            .doc
            .calc
            .items
            .get(i)
            .map(|r| r.max_state)
            .unwrap_or(State::Online);
        let mut states = ui::line().spacing(3);
        for s in [
            State::Offline,
            State::Online,
            State::Active,
            State::Overload,
        ] {
            if s > max {
                continue;
            }
            states = states.add(chip(
                state_name(s).to_string(),
                item.state == s,
                Message::MenuState(s),
            ));
        }
        col = col.add(container(states.wrap()).padding([0.0, ui::PAD]));
    }
    if is_drone {
        let stack = drones::stack(&doc.doc.fit, item.type_id);
        col = col.add(
            container(
                row![
                    chip(
                        "Launch all".to_string(),
                        stack.launched == stack.total(),
                        Message::DroneLaunched(item.type_id, stack.total()),
                    ),
                    chip(
                        "Recall all".to_string(),
                        stack.launched == 0,
                        Message::DroneLaunched(item.type_id, 0),
                    ),
                ]
                .spacing(3),
            )
            .padding([0.0, ui::PAD]),
        );
    }
    if let (Ok(game), Some(ids)) = (&app.game, app.ids)
        && is_module
    {
        let info = game.info();
        let mut charges = ui::line().spacing(3);
        let mut any = false;
        for group in rufa_sim::place::charge_groups(info, &ids, item.type_id) {
            for charge in game.catalog.charges_in_group(group) {
                if !rufa_sim::place::accepts_charge(info, &ids, item.type_id, charge.id) {
                    continue;
                }
                any = true;
                let loaded = item.charge.as_ref().is_some_and(|c| c.type_id == charge.id);
                charges = charges.add(chip(
                    charge.name.clone(),
                    loaded,
                    Message::MenuCharge(Some(charge.id)),
                ));
            }
        }
        if any {
            charges = charges.add(chip(
                "none".to_string(),
                item.charge.is_none(),
                Message::MenuCharge(None),
            ));
            col = col.add(menu_label("CHARGE"));
            col = col.add(container(charges.wrap()).padding([0.0, ui::PAD]));
        }
    }

    col = col.add(ui::rule());
    let mut actions = ui::col().spacing(1);
    if count == 1 {
        actions = actions.add(entry("Show Stats".to_string(), Message::ItemStats(Some(i))));
        if app.worn_from_cargo(i).is_some() {
            actions = actions.add(entry("Use".to_string(), Message::WearFromCargo(i, false)));
            actions = actions.add(entry(
                "Use And Keep In Cargo".to_string(),
                Message::WearFromCargo(i, true),
            ));
        }
    }
    actions = actions.add(entry("Market Group".to_string(), Message::MenuMarketJump));
    if is_module {
        actions = actions.add(entry(
            format!("Fill With {}", ui::clip(&name, 28)),
            Message::MenuFill,
        ));
    }
    if is_drone {
        actions = actions.add(entry("Fill The Drone Bay".to_string(), Message::MenuFill));
    }
    if item.slot != Slot::Cargo && count == 1 {
        actions = actions.add(entry("Move To Cargo".to_string(), Message::MoveToCargo(i)));
    }
    col = col.add(actions);

    if let Ok(game) = &app.game
        && is_module
    {
        if let Some(ty) = game.sde.get_type(item.type_id) {
            let variants = game.catalog.variations(ty.market_group_id(), ty.group_id());
            if variants.len() > 1 {
                col = col.add(ui::rule());
                col = col.add(variations(app, game, variants, item.type_id));
            }
        }
        let base = item
            .mutation
            .as_ref()
            .map(|m| m.base)
            .unwrap_or(item.type_id);
        let plasmids = rufa_sim::edit::mutaplasmids_for(&game.sde, base);
        if !plasmids.is_empty() {
            col = col.add(ui::rule());
            col = col.add(menu_label("MUTAPLASMID"));
            let mut line = ui::line().spacing(3);
            for p in &plasmids {
                line = line.add(chip(
                    plasmid_grade(app.type_name(*p)),
                    false,
                    Message::MenuMutate(*p),
                ));
            }
            if item.mutation.is_some() {
                line = line.add(chip(
                    "Revert".to_string(),
                    false,
                    Message::RevertMutation(i),
                ));
            }
            col = col.add(container(line.wrap()).padding([0.0, ui::PAD]));
        }
    }

    col = col.add(ui::rule());
    let danger = |label: String, msg: Message| {
        button(
            text(label)
                .size(ui::BODY)
                .width(Length::Fill)
                .wrapping(text::Wrapping::None),
        )
        .padding(ui::pill(ui::PAD))
        .width(Length::Fill)
        .style(theme::menu_danger)
        .on_press(msg)
    };
    let mut removal = ui::col().spacing(1);
    removal = removal.add(danger(
        if count > 1 {
            format!("Remove {count} Items")
        } else {
            "Remove".to_string()
        },
        Message::MenuRemove,
    ));
    removal = removal.add(danger(
        "Remove All Similar".to_string(),
        Message::MenuRemoveSimilar,
    ));
    col = col.add(removal);

    container(ui::scroll(col))
        .padding(ui::GAP)
        .width(width)
        .style(theme::tooltip)
        .boxed()
}

/// The words that tell one mutaplasmid of a module from the next: the grade,
/// with Glorified kept in front of it.
fn plasmid_grade(name: &str) -> String {
    let mut words = name.split(' ');
    match (words.next(), words.next()) {
        (Some("Glorified"), Some(grade)) => format!("Glorified {grade}"),
        (Some(grade), _) => grade.to_string(),
        (None, _) => String::new(),
    }
}

fn menu_label<'a>(s: &'static str) -> El<'a> {
    container(ui::label(s)).padding([0.0, ui::PAD]).boxed()
}

/// The meta groups as tabs and the variants of the open group as rows.
fn variations<'a>(
    app: &App,
    game: &'static rufa_data::Game,
    variants: &'a [rufa_data::TypeRef],
    current: i32,
) -> El<'a> {
    let groups = meta_groups(game, variants);
    let own = groups
        .iter()
        .find(|(_, ids)| ids.iter().any(|(id, _)| *id == current))
        .or(groups.first())
        .map(|(label, _)| *label)
        .unwrap_or("");
    let open = app
        .menu_meta
        .filter(|label| groups.iter().any(|(l, _)| l == label))
        .unwrap_or(own);
    let mut tabs = ui::line().spacing(3);
    for (label, _) in &groups {
        tabs = tabs.add(
            button(text(*label).size(ui::SMALL))
                .padding(ui::pill_tight(7.0))
                .style(theme::chip(*label == open))
                .on_press(Message::MenuMeta(label)),
        );
    }
    let mut col = ui::col().spacing(1);
    col = col.add(menu_label("VARIATIONS"));
    col = col.add(container(tabs.wrap()).padding(iced::Padding {
        top: 0.0,
        right: ui::PAD,
        bottom: ui::GAP,
        left: ui::PAD,
    }));
    for (_, ids) in groups.into_iter().filter(|(label, _)| *label == open) {
        for (id, name) in ids {
            let price = match app.prices.get(id) {
                Some(v) => fmt::short(v),
                None => String::new(),
            };
            col = col.add(
                button(
                    row![
                        container(text(name).size(ui::BODY).wrapping(text::Wrapping::None),)
                            .clip(true)
                            .width(Length::Fill),
                        text(price)
                            .size(ui::SMALL)
                            .color(theme::MUTED)
                            .wrapping(text::Wrapping::None),
                    ]
                    .spacing(ui::GAP_ROW)
                    .align_y(iced::Alignment::Center),
                )
                .padding(ui::pill(ui::PAD))
                .width(Length::Fill)
                .style(theme::menu_item(id == current))
                .on_press(Message::MenuVariant(id)),
            );
        }
    }
    col.boxed()
}

pub(super) fn meta_groups<'a>(
    game: &'static rufa_data::Game,
    variants: &'a [rufa_data::TypeRef],
) -> Vec<(&'static str, Vec<(i32, &'a str)>)> {
    let order: [(i32, &'static str); 7] = [
        (1, "Tech I"),
        (2, "Tech II"),
        (3, "Storyline"),
        (4, "Faction"),
        (6, "Deadspace"),
        (5, "Officer"),
        (0, "Other"),
    ];
    let mut groups: Vec<(&'static str, Vec<(i32, &'a str)>)> =
        order.iter().map(|(_, l)| (*l, Vec::new())).collect();
    for v in variants {
        let meta = game
            .sde
            .get_type(v.id)
            .map(|t| t.meta_group_id())
            .unwrap_or(0);
        let slot = order
            .iter()
            .position(|(m, _)| *m == meta)
            .unwrap_or(order.len() - 1);
        groups[slot].1.push((v.id, v.name.as_str()));
    }
    groups.retain(|(_, list)| !list.is_empty());
    groups
}

fn state_name(state: State) -> &'static str {
    match state {
        State::Offline => "Offline",
        State::Online => "Online",
        State::Active => "Active",
        State::Overload => "Overloaded",
    }
}

fn charge_cell<'a>(i: usize, charge: String, width: f32, icon: Option<image::Handle>) -> El<'a> {
    if charge.is_empty() {
        return space().width(width).boxed();
    }
    let picture: El<'a> = match icon {
        Some(handle) => image(handle)
            .width(14)
            .height(14)
            .border_radius(2.0)
            .boxed(),
        None => space().width(14).height(14).boxed(),
    };
    mouse_area(
        container(
            row![
                picture,
                container(
                    text(ui::clip_px(&charge, width - 18.0, ui::SMALL))
                        .size(ui::SMALL)
                        .color(theme::TEXT_SECONDARY)
                        .wrapping(text::Wrapping::None),
                )
                .clip(true)
                .width(Length::Fill),
            ]
            .spacing(3)
            .align_y(iced::Alignment::Center),
        )
        .clip(true)
        .width(width),
    )
    .on_right_press(Message::LoadCharge(i, None))
    .boxed()
}
