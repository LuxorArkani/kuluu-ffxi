//! The part of the bag window that gives items and gil to an NPC. Tier: client-only.
//!
//! It shows when the target is an NPC that is near. The foot of the bag window puts the selected
//! item in, a click on an item takes it out, and nothing goes to the NPC before the player presses
//! the button. The server gives the items back when the NPC does not want them.

use bevy::prelude::*;
use ffxi_proto::map::container::LOC_INVENTORY;
use ffxi_vocab::gil::group_digits;
use kuluu::view_native::input::CommandTx;
use kuluu_render::hud::action_bar::{SlotIcon, SlotIconLoader};
use kuluu_render::hud::action_model::NPC_INTERACT_YALMS;
use kuluu_render::hud::delivery::current_gil;
use kuluu_render::hud::style::text_font;
use kuluu_render::{MousePointer, SceneState, Target};
use kuluu_session::state::{AgentCommand, TradeStack, NPC_TRADE_ITEMS};
use kuluu_snapshot::{EntityKind, InventoryItem, SceneSnapshot};

use crate::bag::{
    cell_node, icon_node, set_colour, set_display, set_icon, set_text, BagUi, BUTTON_HOVER,
    BUTTON_IDLE, BUTTON_PAD_X_PX, BUTTON_PAD_Y_PX, BUTTON_RADIUS_PX, CELL_BORDER_PX, CELL_GAP_PX,
    CELL_HOVER, CELL_PX, COUNT_FONT_PX, TEXT_FONT_PX,
};
use crate::targeting::distance;
use crate::ui::{palette, UnderPointer};

const ROW_GAP_PX: f32 = 4.0;
/// The amounts that one press adds to the gil.
const GIL_STEPS: [u32; 5] = [10, 100, 1_000, 10_000, 100_000];
/// The place of the gil in the bag.
const GIL_INDEX: u8 = 0;

/// The items and the gil that the player wants to give.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct TradeUi {
    npc: Option<u32>,
    items: Vec<Offered>,
    gil: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Offered {
    index: u8,
    item_no: u16,
    quantity: u32,
}

impl TradeUi {
    /// Put a quantity of an item in. The total is never more than the stack in the bag.
    pub fn add(&mut self, item: &InventoryItem, quantity: u32) {
        if let Some(offered) = self.items.iter_mut().find(|o| o.index == item.index) {
            offered.quantity = (offered.quantity + quantity).min(item.quantity);
        } else if self.items.len() < NPC_TRADE_ITEMS {
            self.items.push(Offered {
                index: item.index,
                item_no: item.item_no,
                quantity: quantity.min(item.quantity),
            });
        }
    }

    fn is_empty(&self) -> bool {
        self.items.is_empty() && self.gil == 0
    }

    /// Take out the items that the bag does not have now.
    fn keep_held(&mut self, snap: &SceneSnapshot) {
        let held = snap.inventory_main();
        self.items.retain(|offered| {
            held.iter().any(|item| {
                item.index == offered.index
                    && item.item_no == offered.item_no
                    && item.quantity >= offered.quantity
                    && !item.locked
            })
        });
        self.gil = self.gil.min(current_gil(snap));
    }

    fn stacks(&self) -> Vec<TradeStack> {
        let gil = (self.gil > 0).then_some(TradeStack {
            index: GIL_INDEX,
            quantity: self.gil,
        });
        let items = self.items.iter().map(|offered| TradeStack {
            index: offered.index,
            quantity: offered.quantity,
        });
        gil.into_iter().chain(items).collect()
    }
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum TradeButton {
    Gil(u32),
    Clear,
    Give,
}

#[derive(Component)]
pub struct TradeRow;

#[derive(Component)]
pub struct TradeTitle;

#[derive(Component)]
pub struct TradeGil;

#[derive(Component)]
pub struct TradeCell(usize);

#[derive(Component)]
pub struct TradeIcon(usize);

#[derive(Component)]
pub struct TradeCount(usize);

/// The NPC that the player can give items to now.
pub fn receiver(snap: &SceneSnapshot, target: Option<u32>) -> Option<&kuluu_snapshot::Entity> {
    let target = target?;
    snap.entities.iter().find(|entity| {
        entity.id == target
            && entity.kind == EntityKind::Npc
            && distance(entity.pos, snap.self_pos.pos) <= NPC_INTERACT_YALMS
    })
}

fn button(kind: TradeButton, label: &str) -> impl Bundle {
    (
        kind,
        Node {
            padding: UiRect::axes(Val::Px(BUTTON_PAD_X_PX), Val::Px(BUTTON_PAD_Y_PX)),
            border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS_PX)),
            ..default()
        },
        BackgroundColor(BUTTON_IDLE),
        Text::new(label),
        text_font(TEXT_FONT_PX),
        TextColor(palette::TEXT),
    )
}

fn line_node() -> Node {
    Node {
        align_items: AlignItems::Center,
        column_gap: Val::Px(CELL_GAP_PX),
        ..default()
    }
}

pub fn spawn_trade(window: &mut ChildSpawnerCommands) {
    window
        .spawn((
            TradeRow,
            Node {
                display: Display::None,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(ROW_GAP_PX),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            row.spawn((
                TradeTitle,
                Text::new(""),
                text_font(TEXT_FONT_PX),
                TextColor(palette::NOTICE),
                Pickable::IGNORE,
            ));
            row.spawn((line_node(), Pickable::IGNORE))
                .with_children(|line| {
                    for place in 0..NPC_TRADE_ITEMS {
                        line.spawn((
                            TradeCell(place),
                            cell_node(CELL_PX),
                            BackgroundColor(palette::WELL),
                            BorderColor::all(palette::EDGE),
                        ))
                        .with_children(|cell| {
                            cell.spawn((
                                TradeIcon(place),
                                ImageNode::default(),
                                icon_node(),
                                Pickable::IGNORE,
                            ));
                            cell.spawn((
                                TradeCount(place),
                                Text::new(""),
                                text_font(COUNT_FONT_PX),
                                TextColor(palette::TEXT),
                                Node {
                                    position_type: PositionType::Absolute,
                                    right: Val::Px(CELL_BORDER_PX),
                                    bottom: Val::Px(0.0),
                                    ..default()
                                },
                                Pickable::IGNORE,
                            ));
                        });
                    }
                    line.spawn((
                        Node {
                            flex_grow: 1.0,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                    line.spawn(button(TradeButton::Clear, "Clear"));
                    line.spawn(button(TradeButton::Give, "Give"));
                });
            row.spawn((line_node(), Pickable::IGNORE))
                .with_children(|line| {
                    line.spawn((
                        TradeGil,
                        Text::new(""),
                        text_font(TEXT_FONT_PX),
                        TextColor(palette::TEXT),
                        Node {
                            flex_grow: 1.0,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                    for step in GIL_STEPS {
                        let label = format!("+{}", group_digits(step));
                        line.spawn(button(TradeButton::Gil(step), &label));
                    }
                });
        });
}

#[allow(clippy::too_many_arguments)]
pub fn trade_input_system(
    mouse: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    under: Res<UnderPointer>,
    scene: Res<SceneState>,
    target: Res<Target>,
    mut bag: ResMut<BagUi>,
    cmd_tx: Option<Res<CommandTx>>,
    cells: Query<&TradeCell>,
    buttons: Query<&TradeButton>,
    mut ui: ResMut<TradeUi>,
) {
    let snap = &scene.snapshot;
    let npc = receiver(snap, target.id).filter(|_| bag.open);
    let mut next = ui.clone();
    if next.npc != npc.map(|npc| npc.id) {
        next = TradeUi {
            npc: npc.map(|npc| npc.id),
            ..default()
        };
    }
    next.keep_held(snap);
    let left =
        mouse.just_released(MouseButton::Left) && !pointer.left_dragged && !pointer.left_drag_ended;
    if let (Some(npc), true) = (npc, left) {
        let cell_under = under.0.iter().find_map(|e| cells.get(*e).ok());
        let button_under = under.0.iter().find_map(|e| buttons.get(*e).ok());
        if let Some(cell) = cell_under.filter(|cell| cell.0 < next.items.len()) {
            next.items.remove(cell.0);
        }
        match button_under {
            Some(TradeButton::Gil(step)) => {
                next.gil = (next.gil + step).min(current_gil(snap));
            }
            Some(TradeButton::Clear) => {
                next.items.clear();
                next.gil = 0;
            }
            Some(TradeButton::Give) if !next.is_empty() => {
                if let Some(cmd_tx) = cmd_tx.as_deref() {
                    let _ = cmd_tx.0.try_send(AgentCommand::GiveToNpc {
                        target_id: npc.id,
                        target_index: npc.act_index,
                        stacks: next.stacks(),
                    });
                }
                next.items.clear();
                next.gil = 0;
                // The NPC can start to speak, and the window is in front of the words.
                bag.open = false;
            }
            _ => {}
        }
    }
    if *ui != next {
        *ui = next;
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_trade(
    scene: Res<SceneState>,
    ui: Res<TradeUi>,
    under: Res<UnderPointer>,
    mut loader: SlotIconLoader,
    mut nodes: ParamSet<(
        Query<&mut Node, With<TradeRow>>,
        Query<(&TradeButton, &mut Node)>,
    )>,
    mut texts: ParamSet<(
        Query<&mut Text, With<TradeTitle>>,
        Query<&mut Text, With<TradeGil>>,
        Query<(&TradeCount, &mut Text)>,
    )>,
    mut icons: Query<(&TradeIcon, &mut ImageNode)>,
    mut fills: ParamSet<(
        Query<(Entity, &mut BackgroundColor), With<TradeButton>>,
        Query<(Entity, &TradeCell, &mut BackgroundColor)>,
    )>,
) {
    let snap = &scene.snapshot;
    if let Ok(mut row) = nodes.p0().single_mut() {
        set_display(&mut row, ui.npc.is_some());
    }
    let Some(npc) = ui.npc else {
        return;
    };
    for (button, mut node) in &mut nodes.p1() {
        let visible = match button {
            TradeButton::Gil(step) => ui.gil + step <= current_gil(snap),
            TradeButton::Clear | TradeButton::Give => !ui.is_empty(),
        };
        set_display(&mut node, visible);
    }
    if let Ok(mut text) = texts.p0().single_mut() {
        let name = snap
            .entities
            .iter()
            .find(|entity| entity.id == npc)
            .and_then(|entity| entity.name.as_deref())
            .unwrap_or("this person");
        set_text(&mut text, format!("Give to {name}"));
    }
    if let Ok(mut text) = texts.p1().single_mut() {
        set_text(&mut text, format!("{} gil", group_digits(ui.gil)));
    }
    for (count, mut text) in &mut texts.p2() {
        let value = match ui.items.get(count.0) {
            Some(offered) if offered.quantity > 1 => offered.quantity.to_string(),
            _ => String::new(),
        };
        set_text(&mut text, value);
    }
    for (icon, mut image) in &mut icons {
        let handle = ui
            .items
            .get(icon.0)
            .and_then(|offered| loader.image(SlotIcon::Item(offered.item_no)));
        set_icon(&mut image, handle, Color::WHITE);
    }
    for (entity, mut fill) in &mut fills.p0() {
        let wanted = if under.0.contains(&entity) {
            BUTTON_HOVER
        } else {
            BUTTON_IDLE
        };
        set_colour(&mut fill.0, wanted);
    }
    for (entity, cell, mut fill) in &mut fills.p1() {
        let wanted = if cell.0 < ui.items.len() && under.0.contains(&entity) {
            CELL_HOVER
        } else {
            palette::WELL
        };
        set_colour(&mut fill.0, wanted);
    }
}

/// The item that the foot of the bag window can put in: an item of the bag that nobody wears.
pub fn can_offer(item: &InventoryItem) -> bool {
    item.container == LOC_INVENTORY && !item.locked
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuluu_snapshot::ContainerView;

    const CRYSTAL: u16 = 4096;
    const GIL: u16 = ffxi_proto::map::GIL_ITEM_NO;

    fn held(index: u8, item_no: u16, quantity: u32) -> InventoryItem {
        InventoryItem {
            container: LOC_INVENTORY,
            index,
            item_no,
            quantity,
            locked: false,
            unselectable: false,
            charges_remaining: None,
            next_use_vana_ts: None,
            use_delay_end_vana_ts: None,
            ready: None,
        }
    }

    #[test]
    fn the_offer_is_never_more_than_the_bag_has() {
        let crystals = held(3, CRYSTAL, 12);
        let mut ui = TradeUi::default();
        ui.add(&crystals, 1);
        ui.add(&crystals, 1);
        assert_eq!(ui.items[0].quantity, 2);
        ui.add(&crystals, 12);
        assert_eq!(ui.items[0].quantity, 12);
        ui.gil = 900;
        let mut snap = SceneSnapshot {
            containers: vec![ContainerView {
                id: LOC_INVENTORY,
                capacity: 30,
                items: vec![held(0, GIL, 500), crystals],
            }],
            ..default()
        };
        ui.keep_held(&snap);
        assert_eq!(
            ui.stacks(),
            vec![
                TradeStack {
                    index: GIL_INDEX,
                    quantity: 500
                },
                TradeStack {
                    index: 3,
                    quantity: 12
                },
            ]
        );
        snap.containers[0].items.truncate(1);
        ui.keep_held(&snap);
        assert!(ui.items.is_empty());
    }

    #[test]
    fn the_offer_has_eight_places() {
        let mut ui = TradeUi::default();
        for index in 1..=10 {
            ui.add(&held(index, CRYSTAL, 1), 1);
        }
        assert_eq!(ui.items.len(), NPC_TRADE_ITEMS);
    }
}
