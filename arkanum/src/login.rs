//! The login screen: the server, the account, and the list of characters. Tier: client-only.
//!
//! The program starts with no session. The player gives the server, the
//! account and the password, and then selects a character. The sign-in runs on
//! the tokio runtime and gives its results to the screen through a channel.
//! The session starts when the lobby gives the character to the map server.
//! The screen keeps the server and the account for the next time, and it does
//! not keep the password.

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use kuluu::view_native::bridge::NativeSource;
use kuluu::view_native::input::CommandTx;
use kuluu_render::hud::style::text_font;
use kuluu_session::lobby_client::CharSlot;
use kuluu_session::reactor::ReactorConfig;
use kuluu_session::{
    auth_client, lobby_client, session, spawn_session_with_reactor, SessionHandle,
};

use crate::library::ServerEvents;
use crate::ui::{palette, UiBlock, UnderPointer};

const PANEL_WIDTH_PX: f32 = 380.0;
const PANEL_PAD_PX: f32 = 22.0;
const PANEL_GAP_PX: f32 = 10.0;
const PANEL_BORDER_PX: f32 = 1.0;
const PANEL_RADIUS_PX: f32 = 8.0;
const TITLE_FONT_PX: f32 = 26.0;
const LABEL_FONT_PX: f32 = 12.0;
const FIELD_FONT_PX: f32 = 16.0;
const BUTTON_FONT_PX: f32 = 16.0;
const MESSAGE_FONT_PX: f32 = 13.0;
const FIELD_PAD_PX: f32 = 8.0;
const FIELD_RADIUS_PX: f32 = 4.0;
const FIELD_BORDER_PX: f32 = 1.0;
const BUTTON_PAD_Y_PX: f32 = 9.0;
const LABEL_GAP_PX: f32 = 3.0;
const PERCENT_FULL: f32 = 100.0;
/// The login screen is over each window of the game.
const LOGIN_LAYER: i32 = 100;
/// The list shows not more characters than this.
const MAX_CHARACTERS: usize = 16;
/// A field does not take more characters than this.
const FIELD_MAX_CHARS: usize = 64;
/// The length of the session key that the lobby takes.
const KEY3_LEN: usize = 20;
const DEFAULT_SERVER: &str = "127.0.0.1";
const SAVED_FILE: &str = "arkanum-login.txt";
const MASK: char = '*';
const CARET: &str = "_";
const BACKDROP: Color = Color::srgb(0.04, 0.045, 0.06);
const FIELD_IDLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.18);
const BUTTON_IDLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.08);
const BUTTON_HOVER: Color = Color::srgba(0.71, 0.64, 0.48, 0.35);
const TITLE: &str = "Arkanum";

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Field {
    Server,
    #[default]
    Account,
    Password,
}

impl Field {
    const EACH: [Field; 3] = [Field::Server, Field::Account, Field::Password];

    fn label(self) -> &'static str {
        match self {
            Field::Server => "Server",
            Field::Account => "Account",
            Field::Password => "Password",
        }
    }

    fn next(self, back: bool) -> Field {
        let at = Field::EACH.iter().position(|f| *f == self).unwrap_or(0);
        let count = Field::EACH.len();
        Field::EACH[if back {
            (at + count - 1) % count
        } else {
            (at + 1) % count
        }]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    #[default]
    Form,
    /// The sign-in is in progress.
    Connecting,
    Characters,
    /// The lobby gives the character to the map server.
    Entering,
    InWorld,
}

/// What the sign-in task tells the screen.
enum Reply {
    Characters(Vec<CharSlot>),
    Ready(Box<session::Config>),
    Failed(String),
}

/// The tokio runtime. It lives as long as the program.
#[derive(Resource)]
pub struct Runtime(pub tokio::runtime::Runtime);

/// The game files, for the session.
#[derive(Resource, Clone)]
pub struct GameFiles(pub Option<Arc<ffxi_dat::DatRoot>>);

#[derive(Resource, Default)]
pub struct Login {
    pub server: String,
    pub account: String,
    password: String,
    field: Field,
    pub phase: Phase,
    message: String,
    characters: Vec<CharSlot>,
    /// The character to enter with no click, from the command line.
    auto_character: Option<String>,
    replies: Option<Mutex<Receiver<Reply>>>,
    choice: Option<tokio::sync::mpsc::Sender<u32>>,
}

/// The line for the player when the server refuses the sign-in.
fn sign_in_failure(reason: &str) -> String {
    if reason.contains("invalid username or password") {
        "The account name or the password is not correct.".to_string()
    } else {
        format!("The sign-in did not work: {reason}")
    }
}

fn saved_path() -> Option<std::path::PathBuf> {
    kuluu_session::config_dir::config_file(SAVED_FILE).ok()
}

/// The server and the account of the last sign-in.
fn load_saved() -> (Option<String>, Option<String>) {
    let text = saved_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_default();
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    (
        lines.next().map(String::from),
        lines.next().map(String::from),
    )
}

fn save(server: &str, account: &str) {
    let Some(path) = saved_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Err(err) = std::fs::write(&path, format!("{server}\n{account}\n")) {
        tracing::warn!(error = %err, "the login screen did not save the server and the account");
    }
}

impl Login {
    /// The screen at the start of the program. Values from the command line come first, then the
    /// values of the last sign-in.
    pub fn at_start(
        server: Option<String>,
        account: Option<String>,
        password: Option<String>,
        character: Option<String>,
    ) -> Self {
        let (saved_server, saved_account) = load_saved();
        let preset = option_env!("ARKANUM_PRESET_HOST").unwrap_or(DEFAULT_SERVER);
        let field = if account.is_some() || saved_account.is_some() {
            Field::Password
        } else {
            Field::Account
        };
        Self {
            server: server
                .or(saved_server)
                .unwrap_or_else(|| preset.to_string()),
            account: account.or(saved_account).unwrap_or_default(),
            password: password.unwrap_or_default(),
            field,
            auto_character: character,
            ..default()
        }
    }

    /// The command line gave the account and the password, so the sign-in starts with no click.
    pub fn starts_alone(&self) -> bool {
        !self.account.is_empty() && !self.password.is_empty() && self.auto_character.is_some()
    }

    fn text(&self, field: Field) -> &str {
        match field {
            Field::Server => &self.server,
            Field::Account => &self.account,
            Field::Password => &self.password,
        }
    }

    fn text_mut(&mut self, field: Field) -> &mut String {
        match field {
            Field::Server => &mut self.server,
            Field::Account => &mut self.account,
            Field::Password => &mut self.password,
        }
    }
}

/// A version of the login protocol.
struct Loader {
    version: &'static str,
    /// The lobby connections have TLS, as the sign-in has.
    lobby_tls: bool,
}

/// The versions that the client gives, the newest first. A server takes one of them and refuses
/// the other ones. The messages are the same in both.
const LOADERS: [Loader; 2] = [
    Loader {
        version: "3.0.0",
        lobby_tls: true,
    },
    Loader {
        version: "2.2.0",
        lobby_tls: false,
    },
];
/// The answer of a server to a version that it does not take has these words.
const VERSION_REFUSAL: &str = "loader version";

/// The address of a server and its three login ports.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Address {
    host: String,
    auth_port: u16,
    data_port: u16,
    view_port: u16,
}

impl Address {
    /// The text is `host` or `host:port`. The port is that of the sign-in, and the other two ports
    /// are moved by the same distance from their usual numbers.
    fn parse(text: &str) -> Self {
        let usual = ffxi_proto::login::LOGIN_AUTH_PORT;
        let (host, auth_port) = text
            .trim()
            .rsplit_once(':')
            .and_then(|(host, port)| Some((host, port.parse().ok()?)))
            .unwrap_or((text.trim(), usual));
        let moved = |port: u16| port.wrapping_add(auth_port.wrapping_sub(usual));
        Self {
            host: host.to_string(),
            auth_port,
            data_port: moved(ffxi_proto::login::LOGIN_DATA_PORT),
            view_port: moved(ffxi_proto::login::LOGIN_VIEW_PORT),
        }
    }
}

async fn sign_in_to_account(
    address: &Address,
    account: &str,
    password: &str,
) -> anyhow::Result<(auth_client::AuthSession, &'static Loader)> {
    let mut refusal = None;
    for loader in &LOADERS {
        let auth = auth_client::AuthClient::with_flavor_and_version(
            address.host.clone(),
            address.auth_port,
            auth_client::AuthFlavor::Json,
            Some(loader.version),
        );
        match auth.login(account, password).await {
            Err(err) if err.to_string().contains(VERSION_REFUSAL) => refusal = Some(err),
            answer => return answer.map(|session| (session, loader)),
        }
    }
    Err(refusal.unwrap_or_else(|| anyhow::anyhow!("The client has no version of the login.")))
}

/// Signs in and opens the lobby. Then waits for the character and gives the configuration of
/// the session.
async fn sign_in(
    server: String,
    account: String,
    password: String,
    dat_root: Option<Arc<ffxi_dat::DatRoot>>,
    replies: Sender<Reply>,
    mut choice: tokio::sync::mpsc::Receiver<u32>,
) {
    let address = Address::parse(&server);
    let (session_auth, loader) = match sign_in_to_account(&address, &account, &password).await {
        Ok(signed_in) => signed_in,
        Err(err) => {
            let _ = replies.send(Reply::Failed(sign_in_failure(&err.to_string())));
            return;
        }
    };
    let lobby =
        lobby_client::LobbyClient::new(address.host.clone(), address.data_port, address.view_port)
            .with_tls(loader.lobby_tls);
    let handle = match lobby.open(&session_auth).await {
        Ok(handle) => handle,
        Err(err) => {
            let _ = replies.send(Reply::Failed(format!("The lobby did not open: {err}")));
            return;
        }
    };
    let _ = replies.send(Reply::Characters(handle.chars().to_vec()));
    // The player went back to the form when the channel closes.
    let Some(char_id) = choice.recv().await else {
        return;
    };
    let mut key3 = [0u8; KEY3_LEN];
    for (i, byte) in key3.iter_mut().enumerate() {
        *byte = (i as u8).wrapping_mul(kuluu::launcher::KEY3_MUL) ^ kuluu::launcher::KEY3_XOR;
    }
    let handoff = match handle.select_by_id(char_id, key3).await {
        Ok(handoff) => handoff,
        Err(err) => {
            let _ = replies.send(Reply::Failed(format!(
                "The character did not enter the world: {err}"
            )));
            return;
        }
    };
    let _ = replies.send(Reply::Ready(Box::new(session::Config {
        server: address.host,
        map_host_override: None,
        auth_port: address.auth_port,
        data_port: address.data_port,
        view_port: address.view_port,
        user: account,
        password,
        char_selection: session::CharSelection::Id(char_id),
        initial_state: Some(session::InitialState {
            auth: session_auth,
            handoff,
        }),
        playonline_session: None,
        user_driven_events: true,
        dat_root,
    })));
}

fn start_sign_in(login: &mut Login, runtime: &Runtime, files: &GameFiles) {
    if login.server.trim().is_empty() || login.account.is_empty() || login.password.is_empty() {
        login.message = "Give the server, the account and the password.".to_string();
        return;
    }
    let (reply_tx, reply_rx) = channel();
    let (choice_tx, choice_rx) = tokio::sync::mpsc::channel(1);
    runtime.0.spawn(sign_in(
        login.server.trim().to_string(),
        login.account.clone(),
        login.password.clone(),
        files.0.clone(),
        reply_tx,
        choice_rx,
    ));
    login.replies = Some(Mutex::new(reply_rx));
    login.choice = Some(choice_tx);
    login.phase = Phase::Connecting;
    login.message = "Signing in...".to_string();
}

fn back_to_form(login: &mut Login, message: String) {
    login.phase = Phase::Form;
    login.message = message;
    login.replies = None;
    login.choice = None;
    login.characters.clear();
    login.auto_character = None;
    login.field = Field::Password;
}

fn enter_world(login: &mut Login, char_id: u32) {
    let sent = login
        .choice
        .as_ref()
        .is_some_and(|choice| choice.try_send(char_id).is_ok());
    if sent {
        login.phase = Phase::Entering;
        login.message = "Entering the world...".to_string();
    }
}

#[derive(Component)]
pub struct LoginScreen;

#[derive(Component)]
pub struct FieldBox(Field);

#[derive(Component)]
pub struct FieldText(Field);

/// The part of the panel that has the three fields and the button.
#[derive(Component)]
pub struct FormPart;

/// The part of the panel that has the list of characters.
#[derive(Component)]
pub struct CharactersPart;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginButton {
    SignIn,
    Back,
    Character(usize),
}

#[derive(Component)]
pub struct CharacterText(usize);

#[derive(Component)]
pub struct LoginMessage;

fn spawn_button(parent: &mut ChildSpawnerCommands, kind: LoginButton, label: &str) {
    parent
        .spawn((
            kind,
            Node {
                justify_content: JustifyContent::Center,
                padding: UiRect::vertical(Val::Px(BUTTON_PAD_Y_PX)),
                border_radius: BorderRadius::all(Val::Px(FIELD_RADIUS_PX)),
                ..default()
            },
            BackgroundColor(BUTTON_IDLE),
        ))
        .with_children(|button| {
            let text = (
                Text::new(label),
                text_font(BUTTON_FONT_PX),
                TextColor(palette::TEXT),
                Pickable::IGNORE,
            );
            match kind {
                LoginButton::Character(index) => button.spawn((CharacterText(index), text)),
                _ => button.spawn(text),
            };
        });
}

fn column() -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Stretch,
        row_gap: Val::Px(PANEL_GAP_PX),
        ..default()
    }
}

pub fn spawn_login(mut commands: Commands) {
    commands
        .spawn((
            LoginScreen,
            UiBlock,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(PERCENT_FULL),
                height: Val::Percent(PERCENT_FULL),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(BACKDROP),
            GlobalZIndex(LOGIN_LAYER),
        ))
        .with_children(|screen| {
            screen
                .spawn((
                    Node {
                        width: Val::Px(PANEL_WIDTH_PX),
                        padding: UiRect::all(Val::Px(PANEL_PAD_PX)),
                        border: UiRect::all(Val::Px(PANEL_BORDER_PX)),
                        border_radius: BorderRadius::all(Val::Px(PANEL_RADIUS_PX)),
                        ..column()
                    },
                    BackgroundColor(palette::WINDOW),
                    BorderColor::all(palette::EDGE),
                ))
                .with_children(|panel| {
                    panel.spawn((
                        Text::new(TITLE),
                        text_font(TITLE_FONT_PX),
                        TextColor(palette::NOTICE),
                        Node {
                            align_self: AlignSelf::Center,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                    panel
                        .spawn((FormPart, column(), Pickable::IGNORE))
                        .with_children(|form| {
                            for field in Field::EACH {
                                form.spawn((
                                    Node {
                                        flex_direction: FlexDirection::Column,
                                        row_gap: Val::Px(LABEL_GAP_PX),
                                        ..default()
                                    },
                                    Pickable::IGNORE,
                                ))
                                .with_children(|row| {
                                    row.spawn((
                                        Text::new(field.label()),
                                        text_font(LABEL_FONT_PX),
                                        TextColor(palette::MUTED),
                                        Pickable::IGNORE,
                                    ));
                                    row.spawn((
                                        FieldBox(field),
                                        Node {
                                            padding: UiRect::all(Val::Px(FIELD_PAD_PX)),
                                            border: UiRect::all(Val::Px(FIELD_BORDER_PX)),
                                            border_radius: BorderRadius::all(Val::Px(
                                                FIELD_RADIUS_PX,
                                            )),
                                            ..default()
                                        },
                                        BackgroundColor(palette::WELL),
                                        BorderColor::all(FIELD_IDLE),
                                    ))
                                    .with_children(|input| {
                                        input.spawn((
                                            FieldText(field),
                                            Text::new(""),
                                            text_font(FIELD_FONT_PX),
                                            TextColor(palette::TEXT),
                                            Pickable::IGNORE,
                                        ));
                                    });
                                });
                            }
                            spawn_button(form, LoginButton::SignIn, "Sign in");
                        });
                    panel
                        .spawn((
                            CharactersPart,
                            Node {
                                display: Display::None,
                                ..column()
                            },
                            Pickable::IGNORE,
                        ))
                        .with_children(|list| {
                            list.spawn((
                                Text::new("Select a character"),
                                text_font(LABEL_FONT_PX),
                                TextColor(palette::MUTED),
                                Pickable::IGNORE,
                            ));
                            for index in 0..MAX_CHARACTERS {
                                spawn_button(list, LoginButton::Character(index), "");
                            }
                            spawn_button(list, LoginButton::Back, "Back");
                        });
                    panel.spawn((
                        LoginMessage,
                        Text::new(""),
                        text_font(MESSAGE_FONT_PX),
                        TextColor(palette::NOTICE),
                        Pickable::IGNORE,
                    ));
                });
        });
}

/// Starts the sign-in at once when the command line gave each value.
pub fn start_alone_system(mut login: ResMut<Login>, runtime: Res<Runtime>, files: Res<GameFiles>) {
    if login.starts_alone() {
        start_sign_in(&mut login, &runtime, &files);
    }
}

/// Takes the results of the sign-in task, and starts the session when the character is ready.
pub fn login_replies_system(
    mut commands: Commands,
    mut login: ResMut<Login>,
    runtime: Res<Runtime>,
) {
    let reply = login
        .replies
        .as_ref()
        .and_then(|replies| replies.lock().ok()?.try_recv().ok());
    match reply {
        None => {}
        Some(Reply::Failed(message)) => back_to_form(&mut login, message),
        Some(Reply::Characters(characters)) => {
            let wanted = login.auto_character.take();
            login.characters = characters;
            login.phase = Phase::Characters;
            login.message.clear();
            if let Some(name) = wanted {
                match login.characters.iter().find(|c| c.name == name) {
                    Some(slot) => {
                        let id = slot.char_id;
                        enter_world(&mut login, id);
                    }
                    None => login.message = format!("The account has no character named {name}."),
                }
            } else if login.characters.is_empty() {
                login.message = "The account has no characters.".to_string();
            }
        }
        Some(Reply::Ready(config)) => {
            save(&login.server, &login.account);
            let SessionHandle {
                state_rx,
                cmd_tx,
                event_tx,
                entity_changes_rx,
                session_task: _,
                folder_task: _,
            } = {
                let _guard = runtime.0.enter();
                spawn_session_with_reactor(*config, ReactorConfig::player())
            };
            commands.insert_resource(ServerEvents(event_tx.subscribe()));
            commands.insert_resource(NativeSource::new(
                runtime.0.handle(),
                state_rx,
                event_tx.subscribe(),
                entity_changes_rx,
            ));
            commands.insert_resource(CommandTx(cmd_tx));
            login.phase = Phase::InWorld;
            login.message.clear();
            login.password.clear();
            login.replies = None;
            login.choice = None;
        }
    }
}

fn push_char(text: &mut String, c: char) {
    if text.chars().count() < FIELD_MAX_CHARS {
        text.push(c);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn login_input_system(
    mut keys: MessageReader<KeyboardInput>,
    held: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    under: Res<UnderPointer>,
    runtime: Res<Runtime>,
    files: Res<GameFiles>,
    boxes: Query<&FieldBox>,
    buttons: Query<&LoginButton>,
    mut login: ResMut<Login>,
) {
    if login.phase == Phase::InWorld {
        keys.clear();
        return;
    }
    let clicked = mouse.just_released(MouseButton::Left);
    let button = under
        .0
        .iter()
        .find_map(|entity| buttons.get(*entity).ok())
        .copied()
        .filter(|_| clicked);
    match (login.phase, button) {
        (Phase::Form, Some(LoginButton::SignIn)) => start_sign_in(&mut login, &runtime, &files),
        (Phase::Characters, Some(LoginButton::Character(index))) => {
            if let Some(id) = login.characters.get(index).map(|slot| slot.char_id) {
                enter_world(&mut login, id);
            }
        }
        (Phase::Characters, Some(LoginButton::Back)) => back_to_form(&mut login, String::new()),
        _ => {}
    }
    if login.phase != Phase::Form {
        keys.clear();
        return;
    }
    if clicked {
        if let Some(field) = under.0.iter().find_map(|entity| boxes.get(*entity).ok()) {
            login.field = field.0;
        }
    }
    let back = held.pressed(KeyCode::ShiftLeft) || held.pressed(KeyCode::ShiftRight);
    for key in keys.read().filter(|key| key.state.is_pressed()) {
        let field = login.field;
        match &key.logical_key {
            Key::Tab => login.field = field.next(back),
            Key::Enter => {
                start_sign_in(&mut login, &runtime, &files);
                break;
            }
            Key::Backspace => {
                login.text_mut(field).pop();
            }
            Key::Space if field != Field::Server => push_char(login.text_mut(field), ' '),
            Key::Character(s) => {
                for c in s.chars().filter(|c| !c.is_control()) {
                    push_char(login.text_mut(field), c);
                }
            }
            _ => {}
        }
    }
}

fn set_text(text: &mut Text, value: String) {
    if text.0 != value {
        text.0 = value;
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
pub fn update_login(
    login: Res<Login>,
    under: Res<UnderPointer>,
    mut nodes: ParamSet<(
        Query<&mut Node, With<LoginScreen>>,
        Query<&mut Node, With<FormPart>>,
        Query<&mut Node, With<CharactersPart>>,
        Query<(Entity, &LoginButton, &mut Node, &mut BackgroundColor)>,
    )>,
    mut texts: ParamSet<(
        Query<(&FieldText, &mut Text)>,
        Query<(&CharacterText, &mut Text)>,
        Query<&mut Text, With<LoginMessage>>,
    )>,
    mut boxes: Query<(&FieldBox, &mut BorderColor)>,
) {
    if let Ok(mut screen) = nodes.p0().single_mut() {
        set_display(&mut screen, shown(login.phase != Phase::InWorld));
    }
    if login.phase == Phase::InWorld {
        return;
    }
    let form = matches!(login.phase, Phase::Form | Phase::Connecting);
    if let Ok(mut part) = nodes.p1().single_mut() {
        set_display(&mut part, shown(form));
    }
    if let Ok(mut part) = nodes.p2().single_mut() {
        set_display(&mut part, shown(!form));
    }
    for (entity, button, mut node, mut fill) in &mut nodes.p3() {
        if let LoginButton::Character(index) = button {
            set_display(&mut node, shown(*index < login.characters.len()));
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
    let typing = login.phase == Phase::Form;
    for (field, mut text) in &mut texts.p0() {
        let value = login.text(field.0);
        let mut line = if field.0 == Field::Password {
            MASK.to_string().repeat(value.chars().count())
        } else {
            value.to_string()
        };
        if typing && field.0 == login.field {
            line.push_str(CARET);
        }
        set_text(&mut text, line);
    }
    for (field, mut border) in &mut boxes {
        let wanted = BorderColor::all(if typing && field.0 == login.field {
            palette::EDGE
        } else {
            FIELD_IDLE
        });
        if *border != wanted {
            *border = wanted;
        }
    }
    for (slot, mut text) in &mut texts.p1() {
        let name = login
            .characters
            .get(slot.0)
            .map(|c| c.name.clone())
            .unwrap_or_default();
        set_text(&mut text, name);
    }
    if let Ok(mut text) = texts.p2().single_mut() {
        set_text(&mut text, login.message.clone());
    }
}

/// Starts the program again at the login screen, for the same server.
pub fn restart_at_login(server: &str) {
    let started = std::env::current_exe().and_then(|exe| {
        std::process::Command::new(exe)
            .arg("--server")
            .arg(server)
            .spawn()
    });
    if let Err(err) = started {
        tracing::warn!(error = %err, "the program did not start again at the login screen");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_port_in_the_address_moves_the_three_login_ports() {
        let usual = Address::parse(" localhost ");
        assert_eq!(
            (usual.host.as_str(), usual.auth_port, usual.view_port),
            ("localhost", 54231, 54001)
        );
        let moved = Address::parse("127.0.0.1:55231");
        assert_eq!(moved.host, "127.0.0.1");
        assert_eq!(
            (moved.auth_port, moved.data_port, moved.view_port),
            (55231, 55230, 55001)
        );
    }

    #[test]
    fn tab_goes_through_the_fields_and_back() {
        assert_eq!(Field::Server.next(false), Field::Account);
        assert_eq!(Field::Password.next(false), Field::Server);
        assert_eq!(Field::Server.next(true), Field::Password);
    }

    #[test]
    fn the_sign_in_starts_alone_only_with_each_value_from_the_command_line() {
        let all = Login {
            account: "a".into(),
            password: "p".into(),
            auto_character: Some("C".into()),
            ..default()
        };
        assert!(all.starts_alone());
        let no_character = Login {
            account: "a".into(),
            password: "p".into(),
            ..default()
        };
        assert!(!no_character.starts_alone());
    }
}
