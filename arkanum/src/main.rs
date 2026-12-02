//! Arkanum: a mouse-first front end on the Kuluu engine. Tier: client-only.
//!
//! This program has the session, the world drawing and the audio of the
//! engine. It has no part of the interface or of the controls of Kuluu: the
//! rules in `INTERACTION-RULES.md` are the specification for those.

mod action_bar;
mod chat;
mod dialogue;
mod frames;
mod menu;
mod movement;
mod portrait;
mod shop;
mod target_frame;
mod targeting;
mod ui;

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
use kuluu_session::reactor::ReactorConfig;
use kuluu_session::{
    auth_client, lobby_client, session, spawn_session_with_reactor, SessionHandle,
};

const WINDOW_TITLE: &str = "Arkanum";
const FIXED_HZ: f64 = 60.0;
/// The length of the session key that the lobby takes.
const KEY3_LEN: usize = 20;
/// One step of the wheel changes the distance of the camera by this fraction.
const WHEEL_ZOOM_STEP: f32 = 0.1;

#[derive(Debug, Parser)]
#[command(name = "arkanum", about = "Arkanum: a mouse-first FFXI client.")]
struct Args {
    #[arg(long, default_value = "127.0.0.1")]
    server: String,
    user: String,
    password: String,
    character: String,
}

/// The session and the tokio runtime it runs on. The runtime lives as long as the program.
struct Started {
    runtime: tokio::runtime::Runtime,
    handle: SessionHandle,
    dat_root: Option<Arc<ffxi_dat::DatRoot>>,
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

/// Signs in, selects the character, and gives the configuration of the session.
async fn sign_in(args: &Args, dat_root: Option<Arc<ffxi_dat::DatRoot>>) -> Result<session::Config> {
    let auth_port = ffxi_proto::login::LOGIN_AUTH_PORT;
    let data_port = ffxi_proto::login::LOGIN_DATA_PORT;
    let view_port = ffxi_proto::login::LOGIN_VIEW_PORT;
    let auth = auth_client::AuthClient::with_flavor_and_version(
        args.server.clone(),
        auth_port,
        auth_client::AuthFlavor::Json,
        None,
    );
    let lobby = lobby_client::LobbyClient::new(args.server.clone(), data_port, view_port);
    let account = auth
        .login(&args.user, &args.password)
        .await
        .map_err(|err| anyhow!("sign in: {err}"))?;
    let handle = lobby
        .open(&account)
        .await
        .map_err(|err| anyhow!("open the lobby: {err}"))?;
    let slot = handle
        .chars()
        .iter()
        .find(|c| c.name == args.character)
        .cloned()
        .ok_or_else(|| anyhow!("the account has no character named '{}'", args.character))?;
    let mut key3 = [0u8; KEY3_LEN];
    for (i, byte) in key3.iter_mut().enumerate() {
        *byte = (i as u8).wrapping_mul(kuluu::launcher::KEY3_MUL) ^ kuluu::launcher::KEY3_XOR;
    }
    let handoff = handle
        .select(slot.char_id, &slot.name, key3)
        .await
        .map_err(|err| anyhow!("select the character: {err}"))?;
    Ok(session::Config {
        server: args.server.clone(),
        map_host_override: None,
        auth_port,
        data_port,
        view_port,
        user: args.user.clone(),
        password: args.password.clone(),
        char_selection: session::CharSelection::Id(slot.char_id),
        initial_state: Some(session::InitialState {
            auth: account,
            handoff,
        }),
        playonline_session: None,
        user_driven_events: true,
        dat_root,
    })
}

fn start(args: &Args) -> Result<Started> {
    let dat_root = locate_game_files();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|err| anyhow!("build the tokio runtime: {err}"))?;
    let config = runtime.block_on(sign_in(args, dat_root.clone()))?;
    let handle = {
        let _guard = runtime.enter();
        spawn_session_with_reactor(config, ReactorConfig::player())
    };
    Ok(Started {
        runtime,
        handle,
        dat_root,
    })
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
    let Started {
        runtime,
        handle,
        dat_root,
    } = start(&args)?;
    let SessionHandle {
        state_rx,
        cmd_tx,
        event_tx,
        entity_changes_rx,
        session_task: _,
        folder_task: _,
    } = handle;

    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: format!("{WINDOW_TITLE} - {}", args.server),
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
    .init_resource::<chat::Chat>();
    insert_dat_roots(&mut app, dat_root);
    app.insert_resource(Time::<Fixed>::from_hz(FIXED_HZ))
        .insert_resource(MouseScheme::Direct)
        .insert_resource(kuluu_render::camera::ChaseBearingHold(true))
        // The world systems of the engine read these three resources of the old interface.
        .init_resource::<kuluu_render::hud::HudPanels>()
        .init_resource::<kuluu_render::hud::graphics_debug::GraphicsDebugState>()
        .init_resource::<kuluu_render::hud::map_screen::MapMarkers>()
        .init_resource::<LocalPlayerPrediction>()
        .init_resource::<obstacles::ObstacleSet>()
        .init_resource::<collision_bvh::ZoneCollisionBvh>()
        .insert_resource(NativeSource::new(
            runtime.handle(),
            state_rx,
            event_tx.subscribe(),
            entity_changes_rx,
        ))
        .insert_resource(CommandTx(cmd_tx));
    kuluu_render::hud::menu::set_root_grouped(true);
    app.add_plugins((
        ViewerCorePlugin::<NativeSource>::default(),
        MousePlugin,
        ui::UiPlugin,
    ));
    // The click rules of Arkanum take the place of the click system of the engine.
    app.insert_resource(kuluu_render::picking::WorldPickingEnabled(false))
        .init_resource::<targeting::Notice>()
        .init_resource::<kuluu_render::hud::action_bar::ActionBar>()
        .init_resource::<action_bar::Picker>()
        .init_resource::<frames::FrameMembers>()
        .init_resource::<dialogue::Dialogue>()
        .init_resource::<shop::ShopUi>()
        .init_resource::<menu::GameMenu>();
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
            menu::spawn_menu,
        ),
    );
    app.add_systems(
        Update,
        (frames::update_frames, frames::frame_click_system)
            .chain()
            .after(ui::pointer_on_ui_system)
            .before(targeting::click_system),
    );
    app.add_systems(
        Update,
        (
            menu::menu_input_system,
            menu::update_menu,
            shop::shop_input_system,
            shop::update_shop,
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
            targeting::drop_lost_target_system,
            kuluu::view_native::input::dispatch_target_change_system,
            target_frame::update_target_frame,
            target_frame::update_notice,
            kuluu_render::hud::target_pointer::update_target_pointer,
        )
            .chain(),
    );
    app.add_systems(Update, kuluu::view_native::input::sync_target_lock_system);
    app.add_systems(
        FixedUpdate,
        (
            obstacles::snapshot_mob_block_radius,
            obstacles::rebuild_obstacles_system,
            movement::move_self_system,
            apply_self_prediction_system,
        )
            .chain(),
    );
    app.add_systems(
        Update,
        (
            wheel_zoom_system,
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
    // The session tasks stop with the runtime.
    drop(runtime);
    Ok(())
}
