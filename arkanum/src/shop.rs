//! The shop window: the stock of the shop and the bag of the player. Tier: client-only.
//!
//! The stock is on the left and the bag is on the right. A click selects an
//! item, and the foot of the window then shows the quantity, the price and the
//! button that buys or sells. A right click on a stock row buys one. A right
//! click on a bag row asks the price of the stack. The server gives the price
//! of a sale, so a sale has two steps. Each command that this module sends is
//! one that the engine already sends.
//!
//! The same window shows the shop of a guild. That shop has a limited stock, and
//! it buys only some items. Its prices are in the lists, so a sale has one step.

use bevy::prelude::*;
use ffxi_vocab::gil::group_digits;
use ffxi_vocab::item_flags::stack_size;
use kuluu::view_native::input::CommandTx;
use kuluu_render::hud::action_bar::{SlotIcon, SlotIconLoader};
use kuluu_render::hud::auction::item_name;
use kuluu_render::hud::delivery::current_gil;
use kuluu_render::hud::shop::{rows_for, ShopMode, ShopRow, SHOP_NO, VENDOR_RANGE_YALMS};
use kuluu_render::hud::style::text_font;
use kuluu_render::{MousePointer, SceneState};
use kuluu_session::state::AgentCommand;
use kuluu_snapshot::{GuildItem, GuildShop, SceneSnapshot, ShopSale};

use crate::ui::{palette, Movable, TextFocus, UiBlock, UnderPointer};

const WINDOW_WIDTH_PX: f32 = 760.0;
const WINDOW_HEIGHT_PX: f32 = 470.0;
const WINDOW_PAD_PX: f32 = 10.0;
const WINDOW_GAP_PX: f32 = 8.0;
const WINDOW_BORDER_PX: f32 = 1.0;
const WINDOW_RADIUS_PX: f32 = 6.0;
const TITLE_FONT_PX: f32 = 15.0;
const HEADING_FONT_PX: f32 = 12.0;
const ROW_FONT_PX: f32 = 13.0;
const FOOT_FONT_PX: f32 = 14.0;
const ROW_HEIGHT_PX: f32 = 28.0;
const ROW_PAD_X_PX: f32 = 6.0;
const ROW_GAP_PX: f32 = 8.0;
const ROW_RADIUS_PX: f32 = 3.0;
const ICON_PX: f32 = 22.0;
const PANE_GAP_PX: f32 = 10.0;
const BUTTON_PAD_X_PX: f32 = 10.0;
const BUTTON_PAD_Y_PX: f32 = 4.0;
const BUTTON_GAP_PX: f32 = 4.0;
const BUTTON_RADIUS_PX: f32 = 4.0;
const HALF_PERCENT: f32 = 50.0;
/// Each list shows this many rows at one time.
const PANE_ROWS: usize = 11;
/// The prices of a guild shop have this many characters, so that the numbers are in one line.
const PRICE_COLUMN: usize = 10;
/// One step of the wheel moves a list by this many rows.
const WHEEL_ROWS: usize = 3;
/// The server does not sell more than this in one purchase.
const MAX_BUY: u32 = 99;
const SMALL_STEP: u32 = 1;
const LARGE_STEP: u32 = 10;
const BUTTON_IDLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.08);
const BUTTON_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.18);
const ROW_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.08);
const ROW_PICKED: Color = Color::srgba(0.71, 0.64, 0.48, 0.30);
const TOO_DEAR: Color = Color::srgb(0.90, 0.45, 0.40);
const FOOT_HINT: &str = "Click an item. A right click buys one, or asks the price of your stack.";
const GUILD_FOOT_HINT: &str = "Click an item. A right click buys one, or sells your stack.";
const NO_GIL: &str = "you do not have the gil";
const SOLD_OUT: &str = "none are left";
const SHOP_FULL: &str = "the shop has enough of these";

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The stock of the shop.
    Stock,
    /// The bag of the player.
    Bag,
}

impl Side {
    fn slot(self) -> usize {
        match self {
            Side::Stock => 0,
            Side::Bag => 1,
        }
    }

    fn heading(self, guild: bool) -> &'static str {
        match (self, guild) {
            (Side::Stock, _) => "For sale",
            (Side::Bag, false) => "Your bag",
            (Side::Bag, true) => "The items in your bag that the guild buys",
        }
    }
}

/// The item that the player selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pick {
    side: Side,
    /// The index in the shop table for the stock, or the slot of the bag.
    index: u8,
    item_no: u16,
    quantity: u32,
}

#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct ShopUi {
    pick: Option<Pick>,
    scroll: [usize; 2],
    /// The player closed the window. It stays closed until the shop goes.
    dismissed: bool,
    /// The number of answers of the guild shop that the window knows.
    trades: u32,
    /// The result of the last trade. It stays until the next click.
    note: Option<String>,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShopButton {
    Close,
    Less(u32),
    More(u32),
    /// Buy, ask the price, or sell.
    Primary,
    Cancel,
}

#[derive(Component)]
pub struct ShopWindow;

#[derive(Component)]
pub struct ShopTitle;

#[derive(Component)]
pub struct PaneHeading(Side);

#[derive(Component)]
pub struct ShopGil;

#[derive(Component)]
pub struct ShopFoot;

/// The part of the foot that has the quantity buttons and the action buttons.
#[derive(Component)]
pub struct ShopControls;

#[derive(Component)]
pub struct Pane(Side);

#[derive(Component)]
pub struct RowNode(Side, usize);

#[derive(Component)]
pub struct RowIcon(Side, usize);

#[derive(Component)]
pub struct RowName(Side, usize);

#[derive(Component)]
pub struct RowPrice(Side, usize);

fn button(kind: ShopButton, label: &str) -> impl Bundle {
    (
        kind,
        Node {
            padding: UiRect::axes(Val::Px(BUTTON_PAD_X_PX), Val::Px(BUTTON_PAD_Y_PX)),
            border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS_PX)),
            ..default()
        },
        BackgroundColor(BUTTON_IDLE),
        Text::new(label),
        text_font(ROW_FONT_PX),
        TextColor(palette::TEXT),
    )
}

fn spawn_pane(window: &mut ChildSpawnerCommands, side: Side) {
    window
        .spawn((
            Pane(side),
            Node {
                flex_grow: 1.0,
                flex_basis: Val::Px(0.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(BUTTON_GAP_PX),
                ..default()
            },
        ))
        .with_children(|pane| {
            pane.spawn((
                PaneHeading(side),
                Text::new(side.heading(false)),
                text_font(HEADING_FONT_PX),
                TextColor(palette::MUTED),
                Pickable::IGNORE,
            ));
            pane.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    height: Val::Px(PANE_ROWS as f32 * ROW_HEIGHT_PX),
                    border_radius: BorderRadius::all(Val::Px(ROW_RADIUS_PX)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(palette::WELL),
                Pickable::IGNORE,
            ))
            .with_children(|list| {
                for row in 0..PANE_ROWS {
                    list.spawn((
                        RowNode(side, row),
                        Node {
                            height: Val::Px(ROW_HEIGHT_PX),
                            flex_shrink: 0.0,
                            padding: UiRect::horizontal(Val::Px(ROW_PAD_X_PX)),
                            column_gap: Val::Px(ROW_GAP_PX),
                            align_items: AlignItems::Center,
                            border_radius: BorderRadius::all(Val::Px(ROW_RADIUS_PX)),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(Color::NONE),
                    ))
                    .with_children(|line| {
                        line.spawn((
                            RowIcon(side, row),
                            ImageNode::default(),
                            Node {
                                width: Val::Px(ICON_PX),
                                height: Val::Px(ICON_PX),
                                flex_shrink: 0.0,
                                ..default()
                            },
                            Pickable::IGNORE,
                        ));
                        line.spawn((
                            RowName(side, row),
                            Text::new(""),
                            text_font(ROW_FONT_PX),
                            TextColor(palette::TEXT),
                            Node {
                                flex_grow: 1.0,
                                ..default()
                            },
                            Pickable::IGNORE,
                        ));
                        line.spawn((
                            RowPrice(side, row),
                            Text::new(""),
                            text_font(ROW_FONT_PX),
                            TextColor(palette::NOTICE),
                            Pickable::IGNORE,
                        ));
                    });
                }
            });
        });
}

pub fn spawn_shop(mut commands: Commands) {
    let home = Vec2::new(-WINDOW_WIDTH_PX / 2.0, -WINDOW_HEIGHT_PX / 2.0);
    commands
        .spawn((
            ShopWindow,
            UiBlock,
            Movable::at("shop", home),
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                left: Val::Percent(HALF_PERCENT),
                top: Val::Percent(HALF_PERCENT),
                margin: UiRect {
                    left: Val::Px(home.x),
                    top: Val::Px(home.y),
                    ..default()
                },
                width: Val::Px(WINDOW_WIDTH_PX),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(WINDOW_GAP_PX),
                padding: UiRect::all(Val::Px(WINDOW_PAD_PX)),
                border: UiRect::all(Val::Px(WINDOW_BORDER_PX)),
                border_radius: BorderRadius::all(Val::Px(WINDOW_RADIUS_PX)),
                ..default()
            },
            BackgroundColor(palette::WINDOW),
            BorderColor::all(palette::EDGE),
            GlobalZIndex(1),
        ))
        .with_children(|window| {
            window
                .spawn((
                    Node {
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|header| {
                    header.spawn((
                        ShopTitle,
                        Text::new("Shop"),
                        text_font(TITLE_FONT_PX),
                        TextColor(palette::TEXT),
                        Pickable::IGNORE,
                    ));
                    header.spawn((
                        ShopGil,
                        Text::new(""),
                        text_font(ROW_FONT_PX),
                        TextColor(palette::NOTICE),
                        Pickable::IGNORE,
                    ));
                    header.spawn(button(ShopButton::Close, "X"));
                });
            window
                .spawn((
                    Node {
                        column_gap: Val::Px(PANE_GAP_PX),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|panes| {
                    spawn_pane(panes, Side::Stock);
                    spawn_pane(panes, Side::Bag);
                });
            window
                .spawn((
                    Node {
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(PANE_GAP_PX),
                        min_height: Val::Px(ROW_HEIGHT_PX),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|foot| {
                    foot.spawn((
                        ShopFoot,
                        Text::new(FOOT_HINT),
                        text_font(FOOT_FONT_PX),
                        TextColor(palette::TEXT),
                        Node {
                            flex_grow: 1.0,
                            flex_basis: Val::Px(0.0),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                    foot.spawn((
                        ShopControls,
                        Node {
                            display: Display::None,
                            column_gap: Val::Px(BUTTON_GAP_PX),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|controls| {
                        controls.spawn(button(ShopButton::Less(LARGE_STEP), "-10"));
                        controls.spawn(button(ShopButton::Less(SMALL_STEP), "-1"));
                        controls.spawn(button(ShopButton::More(SMALL_STEP), "+1"));
                        controls.spawn(button(ShopButton::More(LARGE_STEP), "+10"));
                        controls.spawn(button(ShopButton::Primary, "Buy"));
                        controls.spawn(button(ShopButton::Cancel, "Cancel"));
                    });
                });
        });
}

fn rows(side: Side, snap: &SceneSnapshot) -> Vec<ShopRow> {
    match (side, &snap.guild_shop) {
        (Side::Stock, None) => rows_for(ShopMode::Buy, snap),
        (Side::Bag, None) => rows_for(ShopMode::Sell, snap),
        (Side::Stock, Some(guild)) => guild
            .stock
            .iter()
            .map(|item| ShopRow {
                index: 0,
                item_no: item.item_no,
                price: item.price,
                quantity: u32::from(item.count),
            })
            .collect(),
        (Side::Bag, Some(guild)) => rows_for(ShopMode::Sell, snap)
            .into_iter()
            .filter_map(|row| {
                let price = wanted_item(guild, row.item_no)?.price;
                Some(ShopRow { price, ..row })
            })
            .collect(),
    }
}

fn wanted_item(guild: &GuildShop, item_no: u16) -> Option<GuildItem> {
    guild
        .wanted
        .iter()
        .find(|item| item.item_no == item_no)
        .copied()
}

fn picked_row(pick: &Pick, snap: &SceneSnapshot) -> Option<ShopRow> {
    rows(pick.side, snap)
        .into_iter()
        .find(|row| row.index == pick.index && row.item_no == pick.item_no)
}

/// The largest quantity that the pick can have.
fn quantity_limit(pick: &Pick, snap: &SceneSnapshot) -> u32 {
    let held = picked_row(pick, snap).map_or(0, |row| row.quantity);
    let limit = match (pick.side, &snap.guild_shop) {
        (Side::Stock, None) => MAX_BUY,
        (Side::Bag, None) => held,
        (Side::Stock, Some(_)) => held.min(u32::from(stack_size(pick.item_no))),
        (Side::Bag, Some(guild)) => held.min(wanted_item(guild, pick.item_no).map_or(0, room)),
    };
    limit.max(1)
}

/// The quantity that the guild shop can still buy.
fn room(item: GuildItem) -> u32 {
    u32::from(item.max.saturating_sub(item.count))
}

/// The command of the main button, and of a right click.
fn command(pick: &Pick, snap: &SceneSnapshot) -> AgentCommand {
    let guild = snap.guild_shop.is_some();
    // A guild shop never trades more than a stack, which is below this limit.
    let small = pick.quantity.min(MAX_BUY) as u8;
    match pick.side {
        Side::Stock if guild => AgentCommand::GuildBuy {
            item_no: pick.item_no,
            quantity: small,
        },
        Side::Bag if guild => AgentCommand::GuildSell {
            item_no: pick.item_no,
            item_index: pick.index,
            quantity: small,
        },
        Side::Stock => AgentCommand::ShopBuy {
            shop_no: SHOP_NO,
            shop_index: pick.index,
            qty: pick.quantity,
        },
        Side::Bag if quote(pick, snap).is_some() => AgentCommand::ShopSellConfirm,
        Side::Bag => AgentCommand::ShopSellReq {
            qty: pick.quantity,
            item_no: pick.item_no,
            item_index: pick.index,
        },
    }
}

/// What the player reads after the guild shop answered.
fn trade_note(guild: &GuildShop) -> String {
    let trade = guild.last_trade;
    let verb = if trade.sale { "sold" } else { "bought" };
    match (trade.item_no, trade.quantity) {
        (0, _) if trade.sale => "The shop does not buy that now.".to_string(),
        (0, _) => "The shop did not sell that. Look at your gil and at your bag.".to_string(),
        (item_no, Some(quantity)) => {
            format!("You {verb} {quantity} {}.", item_name(item_no))
        }
        (item_no, None) => format!(
            "The shop took only a part of your stack of {}.",
            item_name(item_no)
        ),
    }
}

/// The price that the server gave for the sale of the pick.
fn quote<'a>(pick: &Pick, snap: &'a SceneSnapshot) -> Option<&'a ShopSale> {
    snap.shop.as_ref()?.pending_sale.as_ref().filter(|sale| {
        pick.side == Side::Bag && sale.item_index == pick.index && sale.item_no == pick.item_no
    })
}

fn last_scroll(count: usize) -> usize {
    count.saturating_sub(PANE_ROWS)
}

fn vendor_gone(snap: &SceneSnapshot, vendor_id: u32) -> bool {
    if vendor_id == 0 {
        return false;
    }
    let own = snap.self_pos.pos;
    match snap.entities.iter().find(|e| e.id == vendor_id) {
        Some(vendor) => {
            let (dx, dy, dz) = (
                vendor.pos.x - own.x,
                vendor.pos.y - own.y,
                vendor.pos.z - own.z,
            );
            (dx * dx + dy * dy + dz * dz).sqrt() > VENDOR_RANGE_YALMS
        }
        None => true,
    }
}

/// The price of the sale goes when the player changes the sale.
fn drop_quote(scene: &mut SceneState, cmd_tx: &CommandTx) {
    let Some(shop) = scene.snapshot.shop.as_mut() else {
        return;
    };
    if shop.pending_sale.take().is_some() {
        let _ = cmd_tx.0.try_send(AgentCommand::ShopSellCancel);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn shop_input_system(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    under: Res<UnderPointer>,
    cmd_tx: Option<Res<CommandTx>>,
    panes: Query<&Pane>,
    row_nodes: Query<&RowNode>,
    buttons: Query<&ShopButton>,
    mut scene: ResMut<SceneState>,
    mut ui: ResMut<ShopUi>,
    mut focus: ResMut<TextFocus>,
    mut last_zone: Local<Option<u16>>,
) {
    let zone = scene.snapshot.zone_id;
    let zoned = zone.is_some() && last_zone.is_some() && *last_zone != zone;
    if zone.is_some() {
        *last_zone = zone;
    }
    let guild = scene.snapshot.guild_shop.as_ref();
    let vendor_id = guild
        .map(|shop| shop.vendor_id)
        .or_else(|| scene.snapshot.shop.as_ref().map(|shop| shop.vendor_id));
    let answer = guild
        .filter(|shop| shop.trades != ui.trades)
        .map(|shop| (shop.trades, trade_note(shop)));
    let (Some(vendor_id), Some(cmd_tx)) = (vendor_id, cmd_tx) else {
        if *ui != ShopUi::default() {
            *ui = ShopUi::default();
        }
        return;
    };
    if ui.dismissed {
        return;
    }
    let mut close = zoned || vendor_gone(&scene.snapshot, vendor_id);
    // Escape closes the window, and that press does nothing else.
    if focus.world_has_keys() && keys.just_pressed(KeyCode::Escape) {
        focus.closed_this_frame = true;
        close = true;
    }

    if let Some((trades, note)) = answer {
        ui.trades = trades;
        ui.note = Some(note);
    }

    // The pick goes when its item goes, and its quantity stays in the limits.
    if let Some(pick) = ui.pick {
        if picked_row(&pick, &scene.snapshot).is_some() {
            let limit = quantity_limit(&pick, &scene.snapshot);
            if pick.quantity > limit {
                ui.pick = Some(Pick {
                    quantity: limit,
                    ..pick
                });
            }
        } else {
            ui.pick = None;
        }
    }

    let side_under = under.0.iter().find_map(|e| panes.get(*e).ok()).map(|p| p.0);
    if let (Some(side), true) = (side_under, pointer.wheel != 0.0) {
        let count = rows(side, &scene.snapshot).len();
        let at = &mut ui.scroll[side.slot()];
        *at = if pointer.wheel < 0.0 {
            at.saturating_add(WHEEL_ROWS)
        } else {
            at.saturating_sub(WHEEL_ROWS)
        }
        .min(last_scroll(count));
    }

    let left =
        mouse.just_released(MouseButton::Left) && !pointer.left_dragged && !pointer.left_drag_ended;
    let right = mouse.just_released(MouseButton::Right)
        && !pointer.right_dragged
        && !pointer.right_drag_ended;
    let row_under = under.0.iter().find_map(|e| row_nodes.get(*e).ok());
    let button_under = under.0.iter().find_map(|e| buttons.get(*e).ok()).copied();

    if let (Some(RowNode(side, row)), true) = (row_under, left || right) {
        let list = rows(*side, &scene.snapshot);
        if let Some(item) = list.get(ui.scroll[side.slot()] + row) {
            drop_quote(&mut scene, &cmd_tx);
            let mut pick = Pick {
                side: *side,
                index: item.index,
                item_no: item.item_no,
                quantity: 1,
            };
            if *side == Side::Bag {
                pick.quantity = quantity_limit(&pick, &scene.snapshot);
            }
            ui.pick = Some(pick);
            ui.note = None;
            if right && foot_line(&pick, &scene.snapshot).2.is_none() {
                let _ = cmd_tx.0.try_send(command(&pick, &scene.snapshot));
            }
        }
    } else if let (Some(kind), true) = (button_under, left) {
        match (kind, ui.pick) {
            (ShopButton::Close, _) => close = true,
            (ShopButton::Less(step), Some(pick)) | (ShopButton::More(step), Some(pick)) => {
                drop_quote(&mut scene, &cmd_tx);
                ui.note = None;
                let limit = quantity_limit(&pick, &scene.snapshot);
                let quantity = if matches!(kind, ShopButton::More(_)) {
                    pick.quantity.saturating_add(step).min(limit)
                } else {
                    pick.quantity.saturating_sub(step).max(1)
                };
                ui.pick = Some(Pick { quantity, ..pick });
            }
            (ShopButton::Primary, Some(pick)) => {
                let _ = cmd_tx.0.try_send(command(&pick, &scene.snapshot));
                if quote(&pick, &scene.snapshot).is_some() {
                    ui.pick = None;
                }
                ui.note = None;
            }
            (ShopButton::Cancel, Some(_)) => {
                drop_quote(&mut scene, &cmd_tx);
                ui.pick = None;
                ui.note = None;
            }
            _ => {}
        }
    }

    if close {
        drop_quote(&mut scene, &cmd_tx);
        let _ = cmd_tx.0.try_send(AgentCommand::CloseShop);
        *ui = ShopUi {
            dismissed: true,
            ..default()
        };
    }
}

/// The line of the foot, the label of the main button, and the reason why the trade cannot be.
fn foot_line(pick: &Pick, snap: &SceneSnapshot) -> (String, &'static str, Option<&'static str>) {
    let name = item_name(pick.item_no);
    let row = picked_row(pick, snap);
    let total = row.map_or(0, |row| row.price.saturating_mul(pick.quantity));
    match pick.side {
        Side::Stock => {
            let sold_out = snap.guild_shop.is_some() && row.is_none_or(|row| row.quantity == 0);
            let problem = if sold_out {
                Some(SOLD_OUT)
            } else if total > current_gil(snap) {
                Some(NO_GIL)
            } else {
                None
            };
            let line = format!(
                "Buy {} {name} for {} gil",
                pick.quantity,
                group_digits(total)
            );
            (line, "Buy", problem)
        }
        Side::Bag if snap.guild_shop.is_some() => {
            let full = snap
                .guild_shop
                .as_ref()
                .and_then(|guild| wanted_item(guild, pick.item_no))
                .is_none_or(|item| room(item) == 0);
            let line = format!(
                "Sell {} {name} for {} gil",
                pick.quantity,
                group_digits(total)
            );
            (line, "Sell", full.then_some(SHOP_FULL))
        }
        Side::Bag => match quote(pick, snap) {
            Some(sale) => (
                format!(
                    "Sell {} {name} for {} gil?",
                    sale.count,
                    group_digits(sale.total_gil())
                ),
                "Sell",
                None,
            ),
            None => (format!("Sell {} {name}", pick.quantity), "Get price", None),
        },
    }
}

fn set_text(text: &mut Text, value: String) {
    if text.0 != value {
        text.0 = value;
    }
}

fn set_colour(colour: &mut Color, value: Color) {
    if *colour != value {
        *colour = value;
    }
}

fn set_display(node: &mut Node, display: Display) {
    if node.display != display {
        node.display = display;
    }
}

fn shown(visible: bool) -> Display {
    if visible {
        Display::Flex
    } else {
        Display::None
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_shop(
    scene: Res<SceneState>,
    ui: Res<ShopUi>,
    under: Res<UnderPointer>,
    mut loader: SlotIconLoader,
    mut nodes: ParamSet<(
        Query<&mut Node, With<ShopWindow>>,
        Query<&mut Node, With<ShopControls>>,
        Query<(&RowIcon, &mut ImageNode, &mut Node)>,
    )>,
    mut texts: ParamSet<(
        Query<(&mut Text, Has<ShopTitle>), Or<(With<ShopGil>, With<ShopTitle>)>>,
        Query<(&mut Text, &mut TextColor), With<ShopFoot>>,
        Query<(&RowName, &mut Text)>,
        Query<(&RowPrice, &mut Text)>,
        Query<(&ShopButton, &mut Text)>,
        Query<(&PaneHeading, &mut Text)>,
    )>,
    mut fills: ParamSet<(
        Query<(Entity, &RowNode, &mut BackgroundColor)>,
        Query<(Entity, &mut BackgroundColor), With<ShopButton>>,
    )>,
) {
    let snap = &scene.snapshot;
    let guild = snap.guild_shop.is_some();
    let open = (guild || snap.shop.is_some()) && !ui.dismissed;
    if let Ok(mut window) = nodes.p0().single_mut() {
        set_display(&mut window, shown(open));
    }
    if !open {
        return;
    }
    let lists = [rows(Side::Stock, snap), rows(Side::Bag, snap)];
    let item_at = |side: Side, row: usize| lists[side.slot()].get(ui.scroll[side.slot()] + row);
    let gil = current_gil(snap);

    for (mut text, title) in &mut texts.p0() {
        let value = match (title, guild) {
            (true, true) => "Guild shop".to_string(),
            (true, false) => "Shop".to_string(),
            (false, _) => format!("Your gil: {}", group_digits(gil)),
        };
        set_text(&mut text, value);
    }
    for (heading, mut text) in &mut texts.p5() {
        set_text(&mut text, heading.0.heading(guild).to_string());
    }
    let foot = ui.pick.as_ref().map(|pick| foot_line(pick, snap));
    if let Ok((mut text, mut colour)) = texts.p1().single_mut() {
        let (line, wanted) = match (&ui.note, &foot) {
            (Some(note), _) => (note.clone(), palette::NOTICE),
            (None, Some((line, _, None))) => (line.clone(), palette::TEXT),
            (None, Some((line, _, Some(problem)))) => (format!("{line} - {problem}"), TOO_DEAR),
            (None, None) if guild => (GUILD_FOOT_HINT.to_string(), palette::MUTED),
            (None, None) => (FOOT_HINT.to_string(), palette::MUTED),
        };
        set_text(&mut text, line);
        set_colour(&mut colour.0, wanted);
    }
    if let Ok(mut controls) = nodes.p1().single_mut() {
        set_display(&mut controls, shown(ui.pick.is_some()));
    }
    for (button, mut text) in &mut texts.p4() {
        if let (ShopButton::Primary, Some((_, label, _))) = (button, &foot) {
            set_text(&mut text, label.to_string());
        }
    }
    for (icon, mut image, mut node) in &mut nodes.p2() {
        let handle =
            item_at(icon.0, icon.1).and_then(|item| loader.image(SlotIcon::Item(item.item_no)));
        // The place of the icon stays, so that the names are in one line.
        let wanted = if handle.is_some() {
            Color::WHITE
        } else {
            Color::NONE
        };
        set_colour(&mut image.color, wanted);
        if let Some(handle) = handle {
            if image.image != handle {
                image.image = handle;
            }
        }
        set_display(&mut node, Display::Flex);
    }
    for (name, mut text) in &mut texts.p2() {
        let value = match item_at(name.0, name.1) {
            Some(item) if name.0 == Side::Bag && item.quantity > 1 => {
                format!("{} x{}", item_name(item.item_no), item.quantity)
            }
            Some(item) => item_name(item.item_no),
            None => String::new(),
        };
        set_text(&mut text, value);
    }
    for (price, mut text) in &mut texts.p3() {
        let value = match item_at(price.0, price.1) {
            Some(item) if guild && price.0 == Side::Stock => {
                let price = group_digits(item.price);
                format!("{} left{price:>PRICE_COLUMN$}", item.quantity)
            }
            Some(item) if guild || price.0 == Side::Stock => group_digits(item.price),
            _ => String::new(),
        };
        set_text(&mut text, value);
    }
    for (entity, row, mut fill) in &mut fills.p0() {
        let item = item_at(row.0, row.1);
        let picked = item.is_some_and(|item| {
            ui.pick.is_some_and(|pick| {
                pick.side == row.0 && pick.index == item.index && pick.item_no == item.item_no
            })
        });
        let wanted = if picked {
            ROW_PICKED
        } else if item.is_some() && under.0.contains(&entity) {
            ROW_HOVER
        } else {
            Color::NONE
        };
        set_colour(&mut fill.0, wanted);
    }
    for (entity, mut fill) in &mut fills.p1() {
        let wanted = if under.0.contains(&entity) {
            BUTTON_HOVER
        } else {
            BUTTON_IDLE
        };
        set_colour(&mut fill.0, wanted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuluu_snapshot::{ShopItem, ShopState};

    fn shop_snapshot() -> SceneSnapshot {
        SceneSnapshot {
            shop: Some(ShopState {
                items: vec![ShopItem {
                    price: 120,
                    item_no: 4112,
                    shop_index: 3,
                    skill: 0,
                    guild_info: 0,
                }],
                ..default()
            }),
            ..default()
        }
    }

    #[test]
    fn the_foot_gives_the_total_and_says_when_the_gil_is_short() {
        let snap = shop_snapshot();
        let pick = Pick {
            side: Side::Stock,
            index: 3,
            item_no: 4112,
            quantity: 5,
        };
        let (line, label, problem) = foot_line(&pick, &snap);
        assert!(line.contains("600 gil"), "{line}");
        assert_eq!(label, "Buy");
        assert_eq!(problem, Some(NO_GIL), "the snapshot has no gil");
    }

    #[test]
    fn a_guild_shop_sells_no_more_than_its_stock_and_a_stack() {
        const IRON_ORE: u16 = 643;
        let item = |count| GuildItem {
            item_no: IRON_ORE,
            count,
            max: 240,
            price: 675,
        };
        let snap = |count| SceneSnapshot {
            guild_shop: Some(GuildShop {
                stock: vec![item(count)],
                ..default()
            }),
            ..default()
        };
        let pick = Pick {
            side: Side::Stock,
            index: 0,
            item_no: IRON_ORE,
            quantity: 3,
        };
        assert_eq!(
            quantity_limit(&pick, &snap(200)),
            u32::from(stack_size(IRON_ORE))
        );
        assert_eq!(quantity_limit(&pick, &snap(5)), 5);
        assert_eq!(foot_line(&pick, &snap(0)).2, Some(SOLD_OUT));
        assert!(matches!(
            command(&pick, &snap(200)),
            AgentCommand::GuildBuy {
                item_no: IRON_ORE,
                quantity: 3
            }
        ));
    }

    #[test]
    fn a_sale_asks_the_price_first_and_then_shows_the_price_of_the_server() {
        let mut snap = shop_snapshot();
        let pick = Pick {
            side: Side::Bag,
            index: 7,
            item_no: 856,
            quantity: 3,
        };
        assert_eq!(foot_line(&pick, &snap).1, "Get price");
        snap.shop.as_mut().unwrap().pending_sale = Some(ShopSale {
            item_index: 7,
            item_no: 856,
            unit_price: 40,
            count: 3,
        });
        let (line, label, _) = foot_line(&pick, &snap);
        assert_eq!(label, "Sell");
        assert!(line.contains("120 gil"), "{line}");
    }

    #[test]
    fn a_list_stops_when_its_last_row_is_on_the_last_line() {
        assert_eq!(last_scroll(PANE_ROWS), 0);
        assert_eq!(last_scroll(PANE_ROWS + 4), 4);
    }
}
