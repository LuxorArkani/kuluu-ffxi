//! The single style source for the entire HUD: in-game windows (menus, items,
//! shop, trade, dialog…) *and* dev/diagnostic overlays (diagnostics bar,
//! stage bar, network status, mesh debug). Everything takes colors and frames
//! from here so they cannot drift apart; the old `hud::palette` dev-overlay
//! module was folded into `theme` and removed.

use bevy::prelude::*;

/// Menus draw above the chat stack (which owns the lower-left quadrant), matching
/// the other pop-up windows (target-action / quick-action at 20, trade at 25).
pub const WINDOW_Z: i32 = 20;

/// Retail stacks the self, target, and party panels in one right-hand column, so
/// their width, inset, and gap are a shared contract, not independent tunings.
/// `hud::panel_column` owns the stacking; panels never position themselves
/// relative to each other.
pub const PANEL_WIDTH_PX: f32 = 220.0;
pub const PANEL_COLUMN_RIGHT_PX: f32 = 8.0;
/// Clearance under the column, leaving the chat stack's top edge visible.
pub const PANEL_COLUMN_BOTTOM_PX: f32 = 28.0;
pub const PANEL_COLUMN_GAP_PX: f32 = 8.0;

/// The HUD theme: a translucent charcoal frame with a pale gold edge, cream
/// title text, near-white body text, and a golden cursor highlight on the
/// focused row/slot. It matches `hud::window::palette`. These are deliberate
/// tunings (retail ships no palette file to scrape), named here per
/// no-magic-numbers.
pub mod theme {
    use bevy::prelude::Color;

    pub const FRAME_BG: Color = Color::srgba(0.169, 0.176, 0.192, 0.90);
    // Opaque FRAME_BG for map surfaces only: a translucent backing behind the
    // minimap/map image shimmers where the map texture is transparent, because
    // the alpha composites over the live moving 3D scene as the player walks
    // (kuluu-bi1s.1). Opaque backing = static fill, no edge flash.
    pub const MAP_BACKING: Color = Color::srgb(0.169, 0.176, 0.192);
    pub const FRAME_EDGE: Color = Color::srgb(0.710, 0.639, 0.478);
    pub const TITLE: Color = Color::srgb(0.945, 0.906, 0.776);
    pub const TEXT: Color = Color::srgb(0.925, 0.933, 0.949);
    pub const MUTED: Color = Color::srgb(0.72, 0.73, 0.76);
    pub const CURSOR: Color = Color::srgb(1.0, 0.84, 0.36);
    pub const CURSOR_BG: Color = Color::srgba(0.341, 0.322, 0.247, 0.85);
    pub const CELL_BG: Color = Color::srgba(0.122, 0.129, 0.141, 0.90);
    pub const CELL_EDGE: Color = Color::srgb(0.333, 0.345, 0.373);
    pub const DANGER: Color = Color::srgb(0.95, 0.35, 0.35);
    pub const WARN: Color = Color::srgb(1.0, 0.82, 0.30);
    pub const GOOD: Color = Color::srgb(0.45, 0.90, 0.55);
    pub const FAINT: Color = Color::srgb(0.50, 0.51, 0.55);
}

/// The row prefix marking the cursor in every list menu — "> " on the selected
/// row, two spaces otherwise — so the items, main-menu, quick-action and
/// target-action lists all indent identically.
pub fn cursor_prefix(is_cursor: bool) -> &'static str {
    if is_cursor {
        "> "
    } else {
        "  "
    }
}

const FRAME_RADIUS_PX: f32 = 6.0;

pub fn text_font(size: f32) -> TextFont {
    TextFont {
        font_size: size.into(),
        ..default()
    }
}

/// A framed window panel: translucent navy fill, steel-blue 1px border,
/// column layout. Every game window's outer chrome goes through this.
pub fn window_frame() -> (Node, BackgroundColor, BorderColor) {
    (
        Node {
            padding: UiRect::axes(Val::Px(10.0), Val::Px(8.0)),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(FRAME_RADIUS_PX)),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(2.0),
            ..default()
        },
        BackgroundColor(theme::FRAME_BG),
        BorderColor::all(theme::FRAME_EDGE),
    )
}
