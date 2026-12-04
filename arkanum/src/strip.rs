//! The buttons at the lower right corner, one for each main window. Tier: client-only.

use bevy::prelude::*;
use kuluu_render::hud::style::text_font;
use kuluu_render::MousePointer;

use crate::menu::GameMenu;
use crate::options::{Options, WindowAsks, WindowKey};
use crate::ui::{palette, UiBlock, UnderPointer};

/// The strip has two rows, so that it does not reach the action bar.
const WIDTH_PX: f32 = 300.0;
const EDGE_PX: f32 = 12.0;
const GAP_PX: f32 = 4.0;
const PAD_X_PX: f32 = 7.0;
const PAD_Y_PX: f32 = 4.0;
const BORDER_PX: f32 = 1.0;
const RADIUS_PX: f32 = 4.0;
const FONT_PX: f32 = 13.0;
const HOVER: Color = Color::srgba(0.24, 0.24, 0.26, 0.95);
const MENU_LABEL: &str = "Menu (F10)";
const WINDOWS: [WindowKey; 5] = [
    WindowKey::Companions,
    WindowKey::Character,
    WindowKey::Spells,
    WindowKey::Bag,
    WindowKey::Windows,
];

/// The window of a button. The menu has no window key.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct StripButton(Option<WindowKey>);

pub fn spawn_strip(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(EDGE_PX),
                bottom: Val::Px(EDGE_PX),
                max_width: Val::Px(WIDTH_PX),
                flex_wrap: FlexWrap::Wrap,
                justify_content: JustifyContent::FlexEnd,
                column_gap: Val::Px(GAP_PX),
                row_gap: Val::Px(GAP_PX),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|strip| {
            for window in WINDOWS.map(Some).into_iter().chain([None]) {
                strip.spawn((
                    StripButton(window),
                    UiBlock,
                    Node {
                        padding: UiRect::axes(Val::Px(PAD_X_PX), Val::Px(PAD_Y_PX)),
                        border: UiRect::all(Val::Px(BORDER_PX)),
                        border_radius: BorderRadius::all(Val::Px(RADIUS_PX)),
                        ..default()
                    },
                    BackgroundColor(palette::PANEL),
                    BorderColor::all(palette::EDGE),
                    Text::new(MENU_LABEL),
                    text_font(FONT_PX),
                    TextColor(palette::TEXT),
                ));
            }
        });
}

pub fn strip_system(
    mouse: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    under: Res<UnderPointer>,
    options: Res<Options>,
    mut asks: ResMut<WindowAsks>,
    mut menu: ResMut<GameMenu>,
    mut buttons: Query<(Entity, &StripButton, &mut Text, &mut BackgroundColor)>,
) {
    let clicked =
        mouse.just_released(MouseButton::Left) && !pointer.left_dragged && !pointer.left_drag_ended;
    for (entity, button, mut text, mut fill) in &mut buttons {
        let over = under.0.contains(&entity);
        match (over && clicked, button.0) {
            (true, Some(window)) => asks.ask(window),
            (true, None) => menu.open = !menu.open,
            (false, _) => {}
        }
        if let Some(window) = button.0 {
            let label = options.label(window);
            if text.0 != label {
                text.0 = label;
            }
        }
        let wanted = if over { HOVER } else { palette::PANEL };
        if fill.0 != wanted {
            fill.0 = wanted;
        }
    }
}
