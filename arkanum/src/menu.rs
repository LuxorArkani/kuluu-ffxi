//! The game menu: go back to the game, open the world settings, log out, or
//! leave now. Tier: client-only.
//!
//! Escape opens the menu when it has nothing else to do, and F10 opens it at
//! any time. A logout takes some seconds on the server. The menu shows the
//! count and stays open until the logout is done or the player stops it. The
//! program closes when the server ends the session.

use bevy::prelude::*;
use kuluu::view_native::input::CommandTx;
use kuluu_render::hud::style::text_font;
use kuluu_render::{MousePointer, SceneState};
use kuluu_session::state::{AgentCommand, ReqLogoutKind};
use kuluu_snapshot::{SceneSnapshot, Stage};

use crate::options::{WindowAsks, WindowKey};
use crate::ui::{palette, Movable, TextFocus, UiBlock, UnderPointer};
use crate::world::WorldUi;

const WINDOW_WIDTH_PX: f32 = 320.0;
const WINDOW_HALF_HEIGHT_PX: f32 = 152.0;
const WINDOW_PAD_PX: f32 = 16.0;
const WINDOW_GAP_PX: f32 = 8.0;
const WINDOW_BORDER_PX: f32 = 1.0;
const WINDOW_RADIUS_PX: f32 = 8.0;
const TITLE_FONT_PX: f32 = 18.0;
const LINE_FONT_PX: f32 = 13.0;
const BUTTON_FONT_PX: f32 = 15.0;
const BUTTON_PAD_Y_PX: f32 = 8.0;
const BUTTON_RADIUS_PX: f32 = 5.0;
const TITLE_GAP_PX: f32 = 6.0;
const HALF_PERCENT: f32 = 50.0;
/// The menu is over each other window.
const MENU_LAYER: i32 = 60;
const BUTTON_IDLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.08);
const BUTTON_HOVER: Color = Color::srgba(0.71, 0.64, 0.48, 0.35);
const TITLE: &str = "Arkanum";
const LEAVE_NOTE: &str =
    "Log out is the safe way. After Leave now, your character stays in the world for a short time.";
const LOST_LINE: &str = "The connection to the server ended.";
/// The server gives the count again each 5 seconds. A count that is older than this is not in
/// progress: the server stopped the logout and did not tell the program.
const COUNT_STALE_SECS: f64 = 8.0;

#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct GameMenu {
    pub open: bool,
    /// The player asked to leave. The program closes when the session ends.
    leaving: bool,
    /// The player stopped the logout. The count of the session can stay after that.
    stopped: bool,
    /// The count of the session did not change for too long.
    stale: bool,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuButton {
    Resume,
    Settings,
    World,
    LogOut,
    StopLogOut,
    LeaveNow,
}

impl MenuButton {
    const EACH: [MenuButton; 6] = [
        MenuButton::Resume,
        MenuButton::Settings,
        MenuButton::World,
        MenuButton::LogOut,
        MenuButton::StopLogOut,
        MenuButton::LeaveNow,
    ];

    fn label(self) -> &'static str {
        match self {
            MenuButton::Resume => "Back to the game",
            MenuButton::Settings => "Settings",
            MenuButton::World => "World settings",
            MenuButton::LogOut => "Log out",
            MenuButton::StopLogOut => "Stop the logout",
            MenuButton::LeaveNow => "Leave now",
        }
    }
}

/// What the menu shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Closed,
    Choices,
    /// The logout is in progress, with this many seconds left.
    LoggingOut(u16),
    /// The session ended and the player did not ask for it.
    Lost,
}

impl View {
    fn shows(self, button: MenuButton) -> bool {
        matches!(
            (self, button),
            (View::Choices, MenuButton::Resume)
                | (View::Choices, MenuButton::Settings)
                | (View::Choices, MenuButton::World)
                | (View::Choices, MenuButton::LogOut)
                | (View::Choices, MenuButton::LeaveNow)
                | (View::LoggingOut(_), MenuButton::StopLogOut)
                | (View::LoggingOut(_), MenuButton::LeaveNow)
                | (View::Lost, MenuButton::LeaveNow)
        )
    }

    fn line(self) -> String {
        match self {
            View::Closed => String::new(),
            View::Choices => LEAVE_NOTE.to_string(),
            View::LoggingOut(seconds) => format!("Logging out in {seconds} seconds."),
            View::Lost => LOST_LINE.to_string(),
        }
    }
}

fn view(menu: &GameMenu, snap: &SceneSnapshot) -> View {
    if snap.stage == Stage::Disconnected {
        return View::Lost;
    }
    match snap.logout_countdown {
        Some(count) if !menu.stopped && !menu.stale => View::LoggingOut(count.seconds_remaining),
        Some(_) if menu.open => View::Choices,
        Some(_) => View::Closed,
        None if menu.open => View::Choices,
        None => View::Closed,
    }
}

#[derive(Component)]
pub struct MenuWindow;

#[derive(Component)]
pub struct MenuLine;

pub fn spawn_menu(mut commands: Commands) {
    let home = Vec2::new(-WINDOW_WIDTH_PX / 2.0, -WINDOW_HALF_HEIGHT_PX);
    commands
        .spawn((
            MenuWindow,
            UiBlock,
            Movable::at("menu", home),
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
                align_items: AlignItems::Stretch,
                row_gap: Val::Px(WINDOW_GAP_PX),
                padding: UiRect::all(Val::Px(WINDOW_PAD_PX)),
                border: UiRect::all(Val::Px(WINDOW_BORDER_PX)),
                border_radius: BorderRadius::all(Val::Px(WINDOW_RADIUS_PX)),
                ..default()
            },
            BackgroundColor(palette::WINDOW),
            BorderColor::all(palette::EDGE),
            GlobalZIndex(MENU_LAYER),
        ))
        .with_children(|window| {
            window.spawn((
                Text::new(TITLE),
                text_font(TITLE_FONT_PX),
                TextColor(palette::NOTICE),
                Node {
                    align_self: AlignSelf::Center,
                    margin: UiRect::bottom(Val::Px(TITLE_GAP_PX)),
                    ..default()
                },
                Pickable::IGNORE,
            ));
            for kind in MenuButton::EACH {
                window
                    .spawn((
                        kind,
                        Node {
                            display: Display::None,
                            justify_content: JustifyContent::Center,
                            padding: UiRect::vertical(Val::Px(BUTTON_PAD_Y_PX)),
                            border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS_PX)),
                            ..default()
                        },
                        BackgroundColor(BUTTON_IDLE),
                    ))
                    .with_children(|button| {
                        button.spawn((
                            Text::new(kind.label()),
                            text_font(BUTTON_FONT_PX),
                            TextColor(palette::TEXT),
                            Pickable::IGNORE,
                        ));
                    });
            }
            window.spawn((
                MenuLine,
                Text::new(""),
                text_font(LINE_FONT_PX),
                TextColor(palette::MUTED),
                Node {
                    align_self: AlignSelf::Center,
                    margin: UiRect::top(Val::Px(TITLE_GAP_PX)),
                    ..default()
                },
                Pickable::IGNORE,
            ));
        });
}

#[allow(clippy::too_many_arguments)]
pub fn menu_input_system(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    under: Res<UnderPointer>,
    scene: Res<SceneState>,
    cmd_tx: Option<Res<CommandTx>>,
    buttons: Query<&MenuButton>,
    login: Res<crate::login::Login>,
    time: Res<Time<Real>>,
    mut last_count: Local<(Option<u16>, f64)>,
    mut menu: ResMut<GameMenu>,
    mut world: ResMut<WorldUi>,
    mut asks: ResMut<WindowAsks>,
    mut focus: ResMut<TextFocus>,
    mut exit: MessageWriter<AppExit>,
) {
    let snap = &scene.snapshot;
    // A new copy of the program starts at the login screen, and this copy stops.
    if menu.leaving && snap.stage == Stage::Disconnected {
        crate::login::restart_at_login(&login.server);
        exit.write_default();
        return;
    }
    let send = |command: AgentCommand| {
        if let Some(cmd_tx) = cmd_tx.as_deref() {
            let _ = cmd_tx.0.try_send(command);
        }
    };
    let count = snap.logout_countdown.map(|count| count.seconds_remaining);
    let at = time.elapsed_secs_f64();
    if last_count.0 != count {
        *last_count = (count, at);
        if menu.stale {
            menu.stale = false;
        }
        if count.is_none() && menu.stopped {
            menu.stopped = false;
        }
    } else if count.is_some() && !menu.stale && at - last_count.1 > COUNT_STALE_SECS {
        menu.stale = true;
        menu.leaving = false;
    }
    let now = view(&menu, snap);
    if focus.world_has_keys() {
        if keys.just_pressed(KeyCode::F10) {
            menu.open = !menu.open;
            focus.closed_this_frame = true;
        } else if keys.just_pressed(KeyCode::Escape) && now == View::Choices {
            // Escape closes the menu, and that press does nothing else.
            menu.open = false;
            focus.closed_this_frame = true;
        }
    }
    let clicked =
        mouse.just_released(MouseButton::Left) && !pointer.left_dragged && !pointer.left_drag_ended;
    let pressed = under
        .0
        .iter()
        .find_map(|entity| buttons.get(*entity).ok())
        .copied()
        .filter(|button| clicked && now.shows(*button));
    match pressed {
        Some(MenuButton::Resume) => menu.open = false,
        Some(MenuButton::Settings) => {
            menu.open = false;
            asks.ask(WindowKey::Settings);
        }
        Some(MenuButton::World) => {
            menu.open = false;
            world.open = true;
        }
        Some(MenuButton::LogOut) => {
            menu.leaving = true;
            menu.stopped = false;
            send(AgentCommand::ReqLogout {
                kind: ReqLogoutKind::LogoutOn,
            });
        }
        Some(MenuButton::StopLogOut) => {
            menu.leaving = false;
            menu.stopped = true;
            menu.open = false;
            send(AgentCommand::ReqLogout {
                kind: ReqLogoutKind::LogoutOff,
            });
        }
        Some(MenuButton::LeaveNow) => {
            send(AgentCommand::Disconnect);
            exit.write_default();
        }
        None => {}
    }
}

#[allow(clippy::type_complexity)]
pub fn update_menu(
    menu: Res<GameMenu>,
    scene: Res<SceneState>,
    under: Res<UnderPointer>,
    mut window: Query<&mut Node, (With<MenuWindow>, Without<MenuButton>)>,
    mut buttons: Query<(Entity, &MenuButton, &mut Node, &mut BackgroundColor), Without<MenuWindow>>,
    mut line: Query<&mut Text, With<MenuLine>>,
) {
    let now = view(&menu, &scene.snapshot);
    if let Ok(mut window) = window.single_mut() {
        let display = if now == View::Closed {
            Display::None
        } else {
            Display::Flex
        };
        if window.display != display {
            window.display = display;
        }
    }
    for (entity, button, mut node, mut fill) in &mut buttons {
        let display = if now.shows(*button) {
            Display::Flex
        } else {
            Display::None
        };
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
    use kuluu_snapshot::LogoutCountdown;

    #[test]
    fn the_menu_shows_the_count_while_the_server_logs_the_character_out() {
        let mut snap = SceneSnapshot::default();
        let closed = GameMenu::default();
        assert_eq!(view(&closed, &snap), View::Closed);
        let open = GameMenu {
            open: true,
            ..default()
        };
        assert_eq!(view(&open, &snap), View::Choices);
        snap.logout_countdown = Some(LogoutCountdown {
            seconds_remaining: 25,
            shutdown: false,
        });
        // The count shows with the menu closed also, so the player can stop the logout.
        assert_eq!(view(&closed, &snap), View::LoggingOut(25));
        assert!(View::LoggingOut(25).shows(MenuButton::StopLogOut));
        assert!(!View::LoggingOut(25).shows(MenuButton::LogOut));
        // The count goes when the player stops the logout, and when the server stops it.
        let stopped = GameMenu {
            stopped: true,
            ..default()
        };
        assert_eq!(view(&stopped, &snap), View::Closed);
        let stale = GameMenu {
            open: true,
            stale: true,
            ..default()
        };
        assert_eq!(view(&stale, &snap), View::Choices);
        snap.stage = Stage::Disconnected;
        assert_eq!(view(&closed, &snap), View::Lost);
        assert!(View::Lost.shows(MenuButton::LeaveNow));
        assert!(!View::Lost.shows(MenuButton::Resume));
    }
}
