//! The window that shows while the character is defeated. Tier: client-only.
//!
//! The window has the time that is left before the server sends the character
//! to its home point, and a button that goes there now. That button asks one
//! time more, because the player can not undo it. When a different player
//! offers Raise or Tractor, the window has the two answers. Each command that
//! this module sends is one that the engine already sends.

use bevy::prelude::*;
use kuluu::view_native::input::CommandTx;
use kuluu_render::hud::style::text_font;
use kuluu_render::{MousePointer, SceneState};
use kuluu_session::state::{ActionKind, AgentCommand};
use kuluu_snapshot::{DeathMenuOffer, SceneSnapshot};

use crate::ui::{palette, UiBlock, UnderPointer};

const WINDOW_WIDTH_PX: f32 = 380.0;
const WINDOW_TOP_PERCENT: f32 = 58.0;
const WINDOW_PAD_PX: f32 = 14.0;
const WINDOW_GAP_PX: f32 = 8.0;
const WINDOW_BORDER_PX: f32 = 1.0;
const WINDOW_RADIUS_PX: f32 = 8.0;
const HALF_PERCENT: f32 = 50.0;
const TITLE_FONT_PX: f32 = 18.0;
const LINE_FONT_PX: f32 = 13.0;
const BUTTON_FONT_PX: f32 = 14.0;
const BUTTON_PAD_X_PX: f32 = 12.0;
const BUTTON_PAD_Y_PX: f32 = 6.0;
const BUTTON_RADIUS_PX: f32 = 5.0;
const WINDOW_LAYER: i32 = 50;
const SECS_PER_MINUTE: u32 = 60;
const BUTTON_IDLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.08);
const BUTTON_HOVER: Color = Color::srgba(0.71, 0.64, 0.48, 0.35);
const TITLE: &str = "You are defeated";
const CONFIRM_LINE: &str = "Go to your home point now? You can not undo this.";

/// The player pressed the button that goes to the home point, and did not confirm yet.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DefeatUi {
    confirm: bool,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefeatButton {
    Home,
    HomeYes,
    HomeNo,
    Accept,
    Decline,
}

impl DefeatButton {
    const EACH: [DefeatButton; 5] = [
        DefeatButton::Accept,
        DefeatButton::Decline,
        DefeatButton::Home,
        DefeatButton::HomeYes,
        DefeatButton::HomeNo,
    ];

    fn label(self) -> &'static str {
        match self {
            DefeatButton::Home => "Go to the home point",
            DefeatButton::HomeYes => "Yes, go now",
            DefeatButton::HomeNo => "No, wait",
            DefeatButton::Accept => "Accept",
            DefeatButton::Decline => "Decline",
        }
    }
}

#[derive(Component)]
pub struct DefeatWindow;

#[derive(Component)]
pub struct DefeatLine;

#[derive(Component)]
pub struct DefeatButtonText;

/// What the window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Hidden,
    /// The character waits, with this many seconds before the server moves it.
    Waiting(Option<u32>),
    Confirm,
    Offer(DeathMenuOffer),
}

impl View {
    fn shows(self, button: DefeatButton) -> bool {
        matches!(
            (self, button),
            (View::Waiting(_), DefeatButton::Home)
                | (View::Confirm, DefeatButton::HomeYes)
                | (View::Confirm, DefeatButton::HomeNo)
                | (View::Offer(_), DefeatButton::Accept)
                | (View::Offer(_), DefeatButton::Decline)
        )
    }

    fn line(self) -> String {
        match self {
            View::Hidden => String::new(),
            View::Waiting(Some(seconds)) => format!(
                "You go to your home point in {}:{:02}. A different player can raise you before that.",
                seconds / SECS_PER_MINUTE,
                seconds % SECS_PER_MINUTE
            ),
            View::Waiting(None) => "A different player can raise you.".to_string(),
            View::Confirm => CONFIRM_LINE.to_string(),
            View::Offer(DeathMenuOffer::Raise) => {
                "A player offers to raise you. Accept?".to_string()
            }
            View::Offer(DeathMenuOffer::Tractor) => {
                "A player offers to pull you to them. Accept?".to_string()
            }
        }
    }
}

fn defeated(snap: &SceneSnapshot) -> bool {
    let own = snap
        .self_char_id
        .and_then(|id| snap.entities.iter().find(|entity| entity.id == id));
    snap.death_homepoint_secs.is_some() || own.is_some_and(|entity| entity.is_dead())
}

fn view(snap: &SceneSnapshot, ui: &DefeatUi) -> View {
    if !defeated(snap) {
        return View::Hidden;
    }
    match snap.death_menu_offer {
        Some(offer) => View::Offer(offer),
        None if ui.confirm => View::Confirm,
        None => View::Waiting(snap.death_homepoint_secs),
    }
}

fn answer(offer: DeathMenuOffer, accept: bool) -> AgentCommand {
    let kind = match offer {
        DeathMenuOffer::Raise => ActionKind::RaiseMenu { accept },
        DeathMenuOffer::Tractor => ActionKind::TractorMenu { accept },
    };
    AgentCommand::Action {
        target_id: 0,
        target_index: 0,
        kind,
    }
}

pub fn spawn_defeat(mut commands: Commands) {
    commands
        .spawn((
            DefeatWindow,
            UiBlock,
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                left: Val::Percent(HALF_PERCENT),
                top: Val::Percent(WINDOW_TOP_PERCENT),
                margin: UiRect::left(Val::Px(-WINDOW_WIDTH_PX / 2.0)),
                width: Val::Px(WINDOW_WIDTH_PX),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(WINDOW_GAP_PX),
                padding: UiRect::all(Val::Px(WINDOW_PAD_PX)),
                border: UiRect::all(Val::Px(WINDOW_BORDER_PX)),
                border_radius: BorderRadius::all(Val::Px(WINDOW_RADIUS_PX)),
                ..default()
            },
            BackgroundColor(palette::WINDOW),
            BorderColor::all(palette::EDGE),
            GlobalZIndex(WINDOW_LAYER),
        ))
        .with_children(|window| {
            window.spawn((
                Text::new(TITLE),
                text_font(TITLE_FONT_PX),
                TextColor(palette::ENEMY),
                Pickable::IGNORE,
            ));
            window.spawn((
                DefeatLine,
                Text::new(""),
                text_font(LINE_FONT_PX),
                TextColor(palette::TEXT),
                TextLayout::justify(Justify::Center),
                Pickable::IGNORE,
            ));
            window
                .spawn((
                    Node {
                        column_gap: Val::Px(WINDOW_GAP_PX),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|row| {
                    for kind in DefeatButton::EACH {
                        row.spawn((
                            kind,
                            Node {
                                display: Display::None,
                                padding: UiRect::axes(
                                    Val::Px(BUTTON_PAD_X_PX),
                                    Val::Px(BUTTON_PAD_Y_PX),
                                ),
                                border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS_PX)),
                                ..default()
                            },
                            BackgroundColor(BUTTON_IDLE),
                        ))
                        .with_children(|button| {
                            button.spawn((
                                DefeatButtonText,
                                Text::new(kind.label()),
                                text_font(BUTTON_FONT_PX),
                                TextColor(palette::TEXT),
                                Pickable::IGNORE,
                            ));
                        });
                    }
                });
        });
}

pub fn defeat_input_system(
    mouse: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    under: Res<UnderPointer>,
    scene: Res<SceneState>,
    cmd_tx: Option<Res<CommandTx>>,
    buttons: Query<&DefeatButton>,
    mut ui: ResMut<DefeatUi>,
) {
    let snap = &scene.snapshot;
    let now = view(snap, &ui);
    let mut confirm = ui.confirm && matches!(now, View::Confirm);
    let clicked =
        mouse.just_released(MouseButton::Left) && !pointer.left_dragged && !pointer.left_drag_ended;
    let pressed = under
        .0
        .iter()
        .find_map(|entity| buttons.get(*entity).ok())
        .copied()
        .filter(|button| clicked && now.shows(*button));
    let send = |command: AgentCommand| {
        if let Some(cmd_tx) = cmd_tx.as_deref() {
            let _ = cmd_tx.0.try_send(command);
        }
    };
    match (pressed, now) {
        (Some(DefeatButton::Home), _) => confirm = true,
        (Some(DefeatButton::HomeNo), _) => confirm = false,
        (Some(DefeatButton::HomeYes), _) => {
            send(AgentCommand::ReturnToHomePoint);
            confirm = false;
        }
        (Some(DefeatButton::Accept), View::Offer(offer)) => send(answer(offer, true)),
        (Some(DefeatButton::Decline), View::Offer(offer)) => send(answer(offer, false)),
        _ => {}
    }
    if ui.confirm != confirm {
        ui.confirm = confirm;
    }
}

#[allow(clippy::type_complexity)]
pub fn update_defeat(
    scene: Res<SceneState>,
    ui: Res<DefeatUi>,
    under: Res<UnderPointer>,
    mut window: Query<&mut Node, (With<DefeatWindow>, Without<DefeatButton>)>,
    mut buttons: Query<
        (Entity, &DefeatButton, &mut Node, &mut BackgroundColor),
        Without<DefeatWindow>,
    >,
    mut line: Query<&mut Text, With<DefeatLine>>,
) {
    let now = view(&scene.snapshot, &ui);
    let shown = |visible: bool| {
        if visible {
            Display::Flex
        } else {
            Display::None
        }
    };
    if let Ok(mut window) = window.single_mut() {
        let display = shown(now != View::Hidden);
        if window.display != display {
            window.display = display;
        }
    }
    for (entity, button, mut node, mut fill) in &mut buttons {
        let display = shown(now.shows(*button));
        if node.display != display {
            node.display = display;
        }
        let wanted = if under.0.contains(&entity) {
            BUTTON_HOVER
        } else {
            BUTTON_IDLE
        };
        if fill.0 != wanted {
            fill.0 = wanted;
        }
    }
    if let Ok(mut text) = line.single_mut() {
        let value = now.line();
        if text.0 != value {
            text.0 = value;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_shows_only_while_the_character_is_defeated() {
        let mut snap = SceneSnapshot::default();
        let ui = DefeatUi::default();
        assert_eq!(view(&snap, &ui), View::Hidden);
        snap.death_homepoint_secs = Some(125);
        assert_eq!(view(&snap, &ui), View::Waiting(Some(125)));
        assert!(View::Waiting(Some(125)).line().contains("2:05"));
        assert!(View::Waiting(None).shows(DefeatButton::Home));
    }

    #[test]
    fn the_home_point_asks_one_time_more_and_an_offer_comes_first() {
        let mut snap = SceneSnapshot {
            death_homepoint_secs: Some(60),
            ..default()
        };
        let asked = DefeatUi { confirm: true };
        assert_eq!(view(&snap, &asked), View::Confirm);
        assert!(View::Confirm.shows(DefeatButton::HomeYes));
        assert!(!View::Confirm.shows(DefeatButton::Home));
        snap.death_menu_offer = Some(DeathMenuOffer::Raise);
        assert_eq!(view(&snap, &asked), View::Offer(DeathMenuOffer::Raise));
        assert!(matches!(
            answer(DeathMenuOffer::Raise, true),
            AgentCommand::Action {
                kind: ActionKind::RaiseMenu { accept: true },
                ..
            }
        ));
    }
}
