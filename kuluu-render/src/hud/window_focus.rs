//! Several menu windows open at one time. Tier: client-only.
//!
//! The input mode holds one menu stack: the focused window, which takes the
//! keys. A window that loses the focus stays on screen, and its stack waits in
//! `WindowFocus`. A press on a window gives it the focus. The cancel key closes
//! the focused window and gives the focus to the window that had it before.
//!
//! Only the Equipment window and the Items window stay open without the focus.
//! Each of them draws from its own state. The list pages share one pane and the
//! dynamic row list, which follow the focused stack only.

use bevy::prelude::*;

use crate::hud::menu::root_grouped;
use crate::hud::window::{HudWindowCloseRequested, HudWindowPressed};
use crate::input_mode::{InputMode, MenuKind, MenuStack};
use crate::keybinds::{Action, Bindings};
use crate::scene::Target;

/// A window that stays open without the focus.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowFamily {
    Equipment,
    Items,
}

impl WindowFamily {
    /// A menu level of this kind shows the window.
    fn shows(self, kind: MenuKind) -> bool {
        match self {
            Self::Equipment => kind == MenuKind::Equipment,
            Self::Items => matches!(kind, MenuKind::Items | MenuKind::UsableItems),
        }
    }
}

/// Root, then the window's own level.
const WINDOW_BASE_DEPTH: usize = 2;

fn stack_family(stack: &MenuStack) -> Option<WindowFamily> {
    let under_root = stack
        .levels
        .first()
        .is_some_and(|l| l.kind == MenuKind::Root);
    match stack.levels.get(1).map(|l| l.kind) {
        Some(MenuKind::Equipment) if under_root => Some(WindowFamily::Equipment),
        Some(MenuKind::Items) if under_root => Some(WindowFamily::Items),
        _ => None,
    }
}

/// The stack as it waits without the focus: at the window's own level, with no list or submenu
/// open over it.
fn at_rest(mut stack: MenuStack) -> MenuStack {
    stack.levels.truncate(WINDOW_BASE_DEPTH);
    stack.absorb_open_minus = false;
    stack
}

#[derive(Resource, Debug, Default)]
pub struct WindowFocus {
    /// The open windows without the focus, oldest first.
    waiting: Vec<MenuStack>,
    last_depth: usize,
    /// The focused window on the last frame.
    last_stack: Option<MenuStack>,
    /// The command panel was opened on this frame, not reached by a step back.
    fresh_root: bool,
}

impl WindowFocus {
    /// The input mode a window draws from when it does not have the focus. `None` when the real
    /// mode is the one to use: the window has the focus, or it is not open.
    pub fn view(&self, family: WindowFamily, mode: &InputMode) -> Option<InputMode> {
        if let InputMode::Menu(stack) = mode {
            if stack_family(stack) == Some(family) {
                return None;
            }
        }
        self.waiting
            .iter()
            .find(|stack| stack_family(stack) == Some(family))
            .map(|stack| InputMode::Menu(stack.clone()))
    }

    fn take(&mut self, family: WindowFamily) -> Option<MenuStack> {
        let at = self
            .waiting
            .iter()
            .position(|stack| stack_family(stack) == Some(family))?;
        Some(self.waiting.remove(at))
    }

    fn park(&mut self, stack: &MenuStack) {
        if let Some(family) = stack_family(stack) {
            self.take(family);
            self.waiting.push(at_rest(stack.clone()));
        }
    }

    /// The mode after the focused window closes: the window that waited last, or the world.
    fn next_mode(&mut self) -> InputMode {
        self.waiting
            .pop()
            .map(InputMode::Menu)
            .unwrap_or(InputMode::World)
    }
}

/// Runs before the key handlers. The open-menu key with a window in focus keeps that window and
/// opens the command panel. The cancel key in the world, with no target and a window waiting,
/// gives that window the focus, so the key handler closes it.
pub fn window_focus_key_system(
    keys: Res<ButtonInput<KeyCode>>,
    bindings: Res<Bindings>,
    target: Option<Res<Target>>,
    mut mode: ResMut<InputMode>,
    mut focus: ResMut<WindowFocus>,
) {
    if !root_grouped() {
        return;
    }
    if bindings.just_pressed(Action::OpenMenu, &keys) {
        let parked = match &*mode {
            InputMode::Menu(stack) if stack_family(stack).is_some() => {
                focus.park(stack);
                true
            }
            _ => false,
        };
        if parked {
            *mode = InputMode::Menu(MenuStack::root());
            focus.fresh_root = true;
        }
        return;
    }
    let no_target = target.is_none_or(|t| t.id.is_none());
    if matches!(*mode, InputMode::World)
        && no_target
        && bindings.just_pressed(Action::ClearTarget, &keys)
    {
        if let Some(stack) = focus.waiting.pop() {
            *mode = InputMode::Menu(stack);
        }
    }
}

/// The Menu button of the action bar opens the command panel. A window in focus stays open and
/// waits. A second press with the panel open closes the panel.
pub fn command_menu_request_system(
    mut requests: MessageReader<crate::hud::action_bar::CommandMenuRequested>,
    mut mode: ResMut<InputMode>,
    mut focus: ResMut<WindowFocus>,
) {
    if requests.read().count() == 0 || !root_grouped() {
        return;
    }
    let next = match &*mode {
        InputMode::World => Some(InputMode::Menu(MenuStack::root())),
        InputMode::Menu(stack) if stack_family(stack).is_some() => {
            focus.park(stack);
            Some(InputMode::Menu(MenuStack::root()))
        }
        InputMode::Menu(stack)
            if stack.levels.len() == 1 && stack.levels[0].kind == MenuKind::Root =>
        {
            Some(focus.next_mode())
        }
        _ => None,
    };
    if let Some(next) = next {
        focus.fresh_root = matches!(next, InputMode::Menu(_));
        *mode = next;
    }
}

/// A press on a waiting window gives it the focus. A close button closes its window.
pub fn window_focus_pointer_system(
    mut pressed: MessageReader<HudWindowPressed>,
    mut closed: MessageReader<HudWindowCloseRequested>,
    families: Query<&WindowFamily>,
    mut mode: ResMut<InputMode>,
    mut focus: ResMut<WindowFocus>,
) {
    let pressed: Vec<WindowFamily> = pressed
        .read()
        .filter_map(|press| families.get(press.window).ok().copied())
        .collect();
    let closed: Vec<WindowFamily> = closed
        .read()
        .filter_map(|close| families.get(close.window).ok().copied())
        .collect();
    if !root_grouped() {
        return;
    }
    if families.is_empty() {
        // The windows are gone with the game session, and so is their state.
        focus.waiting.clear();
        return;
    }
    let focused = |mode: &InputMode| match mode {
        InputMode::Menu(stack) => stack_family(stack),
        _ => None,
    };
    for family in pressed {
        if focused(&mode) == Some(family) || closed.contains(&family) {
            continue;
        }
        let free = matches!(*mode, InputMode::World | InputMode::Menu(_));
        if !free {
            continue;
        }
        let Some(stack) = focus.take(family) else {
            continue;
        };
        if let InputMode::Menu(current) = &*mode {
            focus.park(current);
        }
        *mode = InputMode::Menu(stack);
    }
    for family in closed {
        if focused(&mode) != Some(family) {
            focus.take(family);
            // A window that a quick menu opened is not under the command panel. Its close
            // button closes the full stack.
            let shown_by_mode = matches!(&*mode, InputMode::Menu(stack)
                if stack.levels.iter().any(|level| family.shows(level.kind)));
            if shown_by_mode {
                *mode = focus.next_mode();
            }
            continue;
        }
        let InputMode::Menu(stack) = &mut *mode else {
            continue;
        };
        if stack.levels.len() > WINDOW_BASE_DEPTH {
            stack.pop();
        } else {
            *mode = focus.next_mode();
        }
    }
}

/// The window that takes the focus comes to the front, whether a key or the pointer gave it.
pub fn window_focus_raise_system(
    mode: Res<InputMode>,
    families: Query<(Entity, &WindowFamily)>,
    mut layers: ResMut<crate::hud::window::HudWindowStack>,
    mut last: Local<Option<WindowFamily>>,
    mut commands: Commands,
) {
    let focused = match &*mode {
        InputMode::Menu(stack) => stack_family(stack),
        _ => None,
    };
    if focused == *last {
        return;
    }
    *last = focused;
    let Some(family) = focused else {
        return;
    };
    for (entity, of) in &families {
        if *of == family {
            commands.entity(entity).insert(GlobalZIndex(layers.raise()));
        }
    }
}

/// Runs after the key handlers. A step back that reaches the command panel closes the window
/// instead: the cancel key closes a window, and it opens the panel only from the world.
pub fn window_focus_step_back_system(mut mode: ResMut<InputMode>, mut focus: ResMut<WindowFocus>) {
    let depth = |mode: &InputMode| match mode {
        InputMode::Menu(stack) => stack.levels.len(),
        _ => 0,
    };
    if root_grouped() {
        let at_root = matches!(&*mode, InputMode::Menu(stack)
            if stack.levels.len() == 1
                && stack.levels[0].kind == MenuKind::Root);
        if at_root && focus.last_depth > 1 && !focus.fresh_root {
            *mode = focus.next_mode();
        }
    }
    // A dialog or a prompt took the input mode from the focused window: the window stays open.
    if !matches!(*mode, InputMode::Menu(_) | InputMode::World) {
        if let Some(stack) = focus.last_stack.take() {
            focus.park(&stack);
        }
    }
    focus.fresh_root = false;
    focus.last_depth = depth(&mode);
    focus.last_stack = match &*mode {
        InputMode::Menu(stack) if stack_family(stack).is_some() => Some(stack.clone()),
        _ => None,
    };
}

/// The key that opens and closes the map, when no action has the key.
const MAP_KEY: KeyCode = KeyCode::KeyM;

/// The map key opens the map from the world, and closes the map when it is open.
pub fn map_key_system(
    keys: Res<ButtonInput<KeyCode>>,
    bindings: Res<Bindings>,
    mut mode: ResMut<InputMode>,
) {
    if !root_grouped() || !keys.just_pressed(MAP_KEY) {
        return;
    }
    if bindings
        .iter()
        .any(|(_, bind)| bind == crate::keybinds::KeyBind::new(MAP_KEY))
    {
        return;
    }
    if crate::hud::map_screen::map_open(&mode) {
        *mode = InputMode::World;
    } else if matches!(*mode, InputMode::World) {
        let mut stack = MenuStack::root();
        stack.push(MenuKind::Map);
        *mode = InputMode::Menu(stack);
    }
}
