//! Arkanum: a mouse-first front end on the Kuluu engine. Tier: client-only.
//!
//! This program has the session, the world drawing and the audio of the
//! engine. It has no part of the interface or of the controls of Kuluu: the
//! rules in `INTERACTION-RULES.md` are the specification for those.

mod action_bar;
mod bag;
mod book;
mod calls;
mod chat;
mod companions;
mod control;
mod crafts;
mod creation;
mod defeat;
mod dialogue;
mod foe;
mod frames;
mod friends;
mod hunts;
mod interact;
mod jobs;
mod key_items;
mod library;
mod login;
mod loot;
mod mail;
mod map;
mod market;
mod marks;
mod menu;
mod movement;
mod options;
mod orders;
mod panel;
mod party;
mod portrait;
mod preview;
mod quest_signs;
mod quests;
mod rule_text;
mod rules;
mod sets;
mod settings;
mod sheet;
mod shop;
mod storage;
mod strip;
mod sync;
mod target_frame;
mod targeting;
mod texts;
mod trade;
mod travel;
mod ui;
mod windows;
mod world;

use std::sync::Arc;

use anyhow::{anyhow, Result};
use bevy::prelude::*;
use clap::Parser;
use kuluu::view_native::bridge::NativeSource;
use kuluu::view_native::input::{apply_self_prediction_system, CommandTx, LocalPlayerPrediction};
use kuluu::view_native::walker::obstacles;
use kuluu::view_native::{camera_collision, collision_bvh};
use kuluu_render::camera::ChaseCamera;
use kuluu_render::{MousePlugin, MousePointer, MouseScheme, ViewerCorePlugin};

const WINDOW_TITLE: &str = "Arkanum";
const FIXED_HZ: f64 = 60.0;
/// One step of the wheel changes the distance of the camera by this fraction.
const WHEEL_ZOOM_STEP: f32 = 0.1;

/// With no account, the program starts at the login screen. With the account, the password and
/// the character, it signs in and enters the world with no click.
#[derive(Debug, Parser)]
#[command(name = "arkanum", about = "Arkanum: a mouse-first FFXI client.")]
struct Args {
    #[arg(long)]
    server: Option<String>,
    user: Option<String>,
    password: Option<String>,
    character: Option<String>,
}

fn locate_game_files() -> Option<Arc<ffxi_dat::DatRoot>> {
    match kuluu::ffxi_client::export(&kuluu::launcher_store::load().settings) {
        Ok(located) => tracing::info!(path = %located.path.display(), "game files selected"),
        Err(unresolved) => tracing::warn!(%unresolved, "no game files selected"),
    }
    match ffxi_dat::DatRoot::from_env_or_default() {
        Ok(root) => Some(Arc::new(root)),
        Err(err) => {
            tracing::warn!(error = %err, "the game files were not found");
            None
        }
    }
}

/// Each resource that gives a part of the engine the game files.
fn insert_dat_roots(app: &mut App, dat_root: Option<Arc<ffxi_dat::DatRoot>>) {
    app.insert_resource(kuluu_render::minimap::retail::MinimapDatRoot(
        dat_root.clone(),
    ))
    .insert_resource(kuluu_render::moon_material::MoonDatRoot(dat_root.clone()))
    .insert_resource(kuluu_render::ui_element_atlas::UiElementDatRoot(
        dat_root.clone(),
    ))
    .insert_resource(kuluu_render::cutscene::CutsceneFadeDatRoot(
        dat_root.clone(),
    ))
    .insert_resource(kuluu_render::scheduler_runtime::ActionDatRoot(
        dat_root.clone(),
    ))
    .insert_resource(kuluu_render::ffxi_actor_render::ActorDatRoot(
        dat_root.clone(),
    ))
    .insert_resource(kuluu_render::hud::status_ribbon::StatusIconDatRoot(
        dat_root.clone(),
    ))
    .insert_resource(kuluu_render::hud::item_dat_root::ItemDatRoot(
        dat_root.clone(),
    ))
    .init_resource::<kuluu_render::hud::status_ribbon::StatusIconCache>()
    .init_resource::<kuluu_render::hud::item_dat_root::ItemIconCache>()
    .insert_resource(kuluu_render::ffxi_actor_render::SpellSuffixCache::default())
    .insert_resource(kuluu_render::minimap::retail::MapCalibration::default())
    .insert_resource(kuluu_render::dat_root::SharedDatRoot(dat_root));
}

/// The wheel moves the camera nearer to the character and farther from it.
fn wheel_zoom_system(
    pointer: Res<MousePointer>,
    on_ui: Res<ui::PointerOnUi>,
    chase: Option<ResMut<ChaseCamera>>,
) {
    let Some(mut chase) = chase else {
        return;
    };
    // The wheel on a window moves the list under the pointer.
    if pointer.wheel == 0.0 || on_ui.0 {
        return;
    }
    let scale = 1.0 - pointer.wheel.signum() * WHEEL_ZOOM_STEP;
    let distance = (chase.distance * scale).clamp(ChaseCamera::DIST_MIN, ChaseCamera::DIST_MAX);
    if chase.distance != distance {
        chase.distance = distance;
    }
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();
    let args = Args::parse();
    ffxi_vocab::era::use_level_75_era();
    let dat_root = locate_game_files();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|err| anyhow!("build the tokio runtime: {err}"))?;
    let login = login::Login::at_start(args.server, args.user, args.password, args.character);

    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: format!("{WINDOW_TITLE} - {}", login.server),
                    ..default()
                }),
                ..default()
            })
            .build()
            .disable::<bevy::log::LogPlugin>(),
    );
    app.insert_resource(chat::SlashTable(
        kuluu::view_native::command_surface::CommandSurface::from_dat_root(dat_root.as_deref()),
    ))
    .init_resource::<chat::Chat>()
    .init_resource::<control::ControlAsk>()
    .insert_resource(login::GameFiles(dat_root.clone()))
    .insert_resource(login::Runtime(runtime))
    .insert_resource(login);
    insert_dat_roots(&mut app, dat_root);
    app.insert_resource(options::Options::load())
        .init_resource::<options::WindowAsks>();
    app.insert_resource(Time::<Fixed>::from_hz(FIXED_HZ))
        .insert_resource(MouseScheme::Direct)
        .insert_resource(kuluu_render::camera::ChaseBearingHold(true))
        // The world systems of the engine read these three resources of the old interface.
        .init_resource::<kuluu_render::hud::HudPanels>()
        .init_resource::<kuluu_render::hud::graphics_debug::GraphicsDebugState>()
        .init_resource::<kuluu_render::hud::map_screen::MapMarkers>()
        .init_resource::<LocalPlayerPrediction>()
        .init_resource::<obstacles::ObstacleSet>()
        .init_resource::<collision_bvh::ZoneCollisionBvh>();
    kuluu_render::hud::menu::set_root_grouped(true);
    kuluu_render::nameplate_marker::hide_new_player_mark();
    app.add_plugins((
        ViewerCorePlugin::<NativeSource>::default(),
        MousePlugin,
        ui::UiPlugin,
    ));
    settings::load_engine_settings(&mut app);
    app.add_plugins((
        panel::PanelKitPlugin,
        panel::PanelPlugin::<settings::SettingsUi>::default(),
        panel::PanelPlugin::<windows::WindowsUi>::default(),
        panel::PanelPlugin::<foe::FoeUi>::default(),
        panel::PanelPlugin::<hunts::HuntsUi>::default(),
        panel::PanelPlugin::<storage::StorageUi>::default(),
        panel::PanelPlugin::<travel::TravelUi>::default(),
        panel::PanelPlugin::<jobs::JobsUi>::default(),
        panel::PanelPlugin::<key_items::KeyItemsUi>::default(),
        panel::PanelPlugin::<crafts::CraftsUi>::default(),
        panel::PanelPlugin::<mail::MailUi>::default(),
        panel::PanelPlugin::<market::MarketUi>::default(),
        panel::PanelPlugin::<quests::QuestsUi>::default(),
        panel::PanelPlugin::<friends::FriendsUi>::default(),
        panel::PanelPlugin::<sets::SetsUi>::default(),
    ));
    app.add_plugins(panel::PanelPlugin::<sync::SyncUi>::default());
    // The click rules of Arkanum take the place of the click system of the engine.
    app.insert_resource(kuluu_render::picking::WorldPickingEnabled(false))
        .init_resource::<targeting::Notice>()
        .init_resource::<kuluu_render::hud::action_bar::ActionBar>()
        .init_resource::<action_bar::Picker>()
        .init_resource::<frames::FrameMembers>()
        .init_resource::<dialogue::Dialogue>()
        .init_resource::<shop::ShopUi>()
        .init_resource::<bag::BagUi>()
        .init_resource::<trade::TradeUi>()
        .init_resource::<map::MapUi>()
        .init_resource::<party::PlayerMenu>()
        .init_resource::<defeat::DefeatUi>()
        .init_resource::<book::BookUi>()
        .init_resource::<sheet::SheetUi>()
        .init_resource::<companions::CompanionsUi>()
        .init_resource::<rules::RulesUi>()
        .init_resource::<loot::SharedPool>()
        .init_resource::<menu::GameMenu>()
        .init_resource::<world::WorldUi>()
        .init_resource::<library::Library>()
        .init_resource::<target_frame::WatchState>()
        .init_resource::<texts::Texts>()
        .init_resource::<sets::MacroRun>()
        .init_resource::<marks::MarksUi>()
        .init_resource::<quest_signs::QuestSteps>();
    kuluu::view_native::action_bar::register_store(&mut app);

    app.add_systems(
        Startup,
        (
            kuluu_render::scene::setup_world,
            kuluu_render::camera::spawn_camera,
            kuluu_render::zone_lines::setup_zone_line_assets,
            kuluu_render::camera::configure_gizmo_render_layer,
            kuluu_render::hud::target_pointer::spawn_target_pointer,
            target_frame::spawn_target_frame,
            chat::spawn_chat_window,
            action_bar::spawn_action_bar,
            action_bar::spawn_picker,
            frames::spawn_frames,
            dialogue::spawn_dialogue,
            shop::spawn_shop,
            bag::spawn_bag,
            map::spawn_map,
            party::spawn_party_ui,
            menu::spawn_menu,
            login::spawn_login,
            login::start_alone_system,
        ),
    );
    app.add_systems(
        Startup,
        (
            defeat::spawn_defeat,
            loot::spawn_loot,
            book::spawn_book,
            sheet::spawn_sheet,
            companions::spawn_companions,
            world::spawn_world,
            interact::spawn_prompt,
            strip::spawn_strip,
            marks::spawn_marks,
            quest_signs::spawn_quest_signs,
        ),
    );
    app.add_systems(
        Update,
        (
            login::login_replies_system,
            login::login_input_system,
            login::update_login,
            preview::preview_system,
        )
            .chain()
            .after(ui::pointer_on_ui_system),
    );
    app.add_observer(preview::tag_preview_meshes);
    // The systems of the game run only while the character is in the world.
    let in_world = resource_exists::<CommandTx>;
    app.add_systems(
        Update,
        (
            frames::update_frames,
            frames::update_frame_icons,
            frames::frame_click_system,
            orders::update_orders,
            orders::orders_click_system,
        )
            .chain()
            .run_if(in_world)
            .after(ui::pointer_on_ui_system)
            .before(targeting::click_system),
    );
    app.add_systems(
        Update,
        (trade::trade_input_system, trade::update_trade)
            .chain()
            .run_if(in_world)
            .after(bag::bag_input_system)
            .before(targeting::click_system),
    );
    app.add_systems(
        Update,
        (
            menu::menu_input_system,
            menu::update_menu,
            shop::shop_input_system,
            shop::update_shop,
            bag::bag_input_system,
            bag::update_bag,
            bag::update_bag_detail,
            map::map_input_system,
            map::update_map,
            map::update_map_markers,
            dialogue::dialogue_input_system,
            dialogue::update_dialogue,
            portrait::aim_portrait_system,
            portrait::face_speaker_system,
            dialogue::update_portrait_layout,
            action_bar::picker_input_system,
            action_bar::bar_input_system,
            action_bar::update_action_bar,
            action_bar::update_cast_bar,
            action_bar::update_picker,
        )
            .chain()
            .run_if(in_world)
            .after(chat::chat_input_system)
            .before(targeting::click_system),
    );
    app.add_systems(
        Update,
        (interact::prompt_input_system, interact::update_prompt)
            .chain()
            .run_if(in_world)
            .after(dialogue::dialogue_input_system)
            .before(targeting::click_system),
    );
    app.add_systems(
        Update,
        (
            strip::strip_system.before(bag::bag_input_system),
            settings::bind_key_system,
            settings::engine_settings_system,
        )
            .chain()
            .run_if(in_world)
            .after(chat::chat_input_system),
    );
    app.add_systems(
        Update,
        (
            library::read_documents_system,
            library::hello_system,
            texts::open_texts_system,
            foe::level_tags_system,
            foe::look_system,
            panel::run_lines_system,
            sets::run_sets_system,
        )
            .chain()
            .run_if(in_world)
            .before(panel::PanelSystems),
    );
    app.add_systems(
        Update,
        (
            marks::marks_input_system,
            marks::update_mark_bar,
            marks::update_mark_signs,
            marks::draw_mark_rings,
        )
            .chain()
            .run_if(in_world)
            .after(chat::chat_input_system)
            .before(targeting::click_system),
    );
    app.add_systems(
        Update,
        (
            quest_signs::read_steps_system,
            quest_signs::update_quest_list,
            quest_signs::update_world_signs,
            quest_signs::update_map_signs,
        )
            .chain()
            .run_if(in_world)
            .after(map::update_map_markers)
            .before(targeting::click_system),
    );
    app.add_systems(
        Update,
        (calls::update_calls, calls::vanish_system)
            .chain()
            .run_if(in_world),
    );
    app.add_systems(
        Update,
        (
            party::party_input_system,
            party::update_party_ui,
            defeat::defeat_input_system,
            defeat::update_defeat,
            loot::loot_input_system,
            loot::update_loot,
            book::book_input_system,
            book::update_book,
            sheet::sheet_input_system,
            sheet::update_sheet,
            companions::companions_input_system,
            companions::update_companions,
            companions::update_companions_cells,
            rules::rules_input_system,
            rules::update_rules,
            world::world_input_system,
            world::update_world,
        )
            .chain()
            .run_if(in_world)
            .after(chat::chat_input_system)
            .before(targeting::click_system),
    );
    app.add_systems(
        Update,
        (
            chat::chat_input_system.after(ui::pointer_on_ui_system),
            chat::chat_pointer_system,
            chat::update_chat_window,
            targeting::click_system,
            targeting::tab_system,
            targeting::escape_system,
            targeting::next_enemy_system,
            targeting::drop_lost_target_system,
            targeting::swap_target_system,
            targeting::tell_target_system,
            target_frame::update_target_frame,
            target_frame::update_target_foe,
            target_frame::watch_target_system,
            target_frame::update_target_watch,
            target_frame::update_notice,
            kuluu_render::hud::target_pointer::update_target_pointer,
        )
            .chain()
            .run_if(in_world),
    );
    app.add_systems(
        Update,
        kuluu::view_native::input::sync_target_lock_system.run_if(in_world),
    );
    app.add_systems(
        FixedUpdate,
        (
            obstacles::snapshot_mob_block_radius,
            obstacles::rebuild_obstacles_system,
            movement::move_self_system,
            apply_self_prediction_system,
        )
            .chain()
            .run_if(in_world),
    );
    app.add_systems(
        Update,
        (
            wheel_zoom_system,
            control::control_keys_system.run_if(in_world),
            control::control_glide_system,
            collision_bvh::build_zone_collision_bvh_system,
            camera_collision::resolve_camera
                .before(kuluu_render::nameplate_billboard::update_nameplate_billboards_system),
        )
            .chain(),
    );
    app.add_systems(
        PostUpdate,
        collision_bvh::build_collision_bvh_system
            .after(bevy::transform::TransformSystems::Propagate),
    );

    app.run();
    Ok(())
}
