//! The login screen: the server, the account, the list of characters, and a new character.
//! Tier: client-only.
//!
//! The program starts with no session. The player gives the server, the
//! account and the password, and then selects or makes a character. The sign-in runs on
//! the tokio runtime and gives its results to the screen through a channel.
//! The session starts when the lobby gives the character to the map server.
//! After a new character, the screen signs in again, as the server wants a new lobby
//! connection before that character can enter the world.
//! A character can be deleted from the list. The screen asks first, and after the delete it
//! signs in again for the new list.
//! The screen keeps the server and the account for the next time, and it does
//! not keep the password.

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use kuluu::view_native::bridge::NativeSource;
use kuluu::view_native::input::CommandTx;
use kuluu_render::hud::style::text_font;
use kuluu_session::lobby_client::{CharCreateSpec, CharSlot};
use kuluu_session::reactor::ReactorConfig;
use kuluu_session::{
    auth_client, lobby_client, session, spawn_session_with_reactor, SessionHandle,
};

use crate::creation::{creation_failure, Creation, Pick};
use crate::library::ServerEvents;
use crate::ui::{palette, UiBlock, UnderPointer};

const PANEL_WIDTH_PX: f32 = 380.0;
/// The panel is wider for the choices and the picture of a new character.
const CREATION_WIDTH_PX: f32 = 860.0;
const PICK_LABEL_PX: f32 = 64.0;
const PICK_GAP_PX: f32 = 4.0;
const PICK_FONT_PX: f32 = 13.0;
const PICK_PAD_PX: f32 = 6.0;
const RACE_BASIS_PERCENT: f32 = 23.0;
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
const DELETE_PAD_X_PX: f32 = 12.0;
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
const BUTTON_PICKED: Color = Color::srgba(0.71, 0.64, 0.48, 0.6);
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
    /// The player makes a new character.
    Creating,
    /// The server makes the new character, and the screen signs in again.
    Registering,
    /// The screen asks whether to delete the character.
    Confirming,
    /// The server deletes the character, and the screen signs in again.
    Deleting,
    InWorld,
}

/// What the player wants from the lobby.
enum Choice {
    Enter(u32),
    Create(Box<CharCreateSpec>),
    Delete(u32),
}

/// What the sign-in task tells the screen.
enum Reply {
    Characters(Vec<CharSlot>),
    Ready(Box<session::Config>),
    /// The name of the new character, or why the server did not make it.
    Created(Result<String, String>),
    /// Whether the server deleted the character, or why not.
    Deleted(Result<(), String>),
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
    choice: Option<tokio::sync::mpsc::Sender<Choice>>,
    creation: Creation,
    /// The result of the new character, until the screen signed in again.
    created: Option<Result<String, String>>,
    /// The character in the list that the screen asks to delete.
    doomed: Option<usize>,
    /// The name of the deleted character, or why the server did not delete it, until the
    /// screen signed in again.
    deleted: Option<Result<String, String>>,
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

    /// The race and the face byte of the new character, while the creation form is open.
    pub fn preview_look(&self) -> Option<(u8, u8)> {
        (self.phase.part() == Part::Creation).then(|| self.creation.look())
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
    mut choice: tokio::sync::mpsc::Receiver<Choice>,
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
    let char_id = match choice.recv().await {
        None => return,
        Some(Choice::Enter(char_id)) => char_id,
        Some(Choice::Create(spec)) => {
            let result = match handle.create_character(&session_auth, &spec).await {
                Ok(_) => Ok(spec.name.clone()),
                Err(err) => Err(creation_failure(&format!("{err:#}"))),
            };
            let _ = replies.send(Reply::Created(result));
            return;
        }
        Some(Choice::Delete(char_id)) => {
            let result = handle
                .request_delete(char_id)
                .await
                .map_err(|err| format!("The character was not deleted: {err:#}"));
            let _ = replies.send(Reply::Deleted(result));
            return;
        }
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
    login.created = None;
    login.doomed = None;
    login.deleted = None;
    login.field = Field::Password;
}

fn send_choice(login: &Login, choice: Choice) -> bool {
    login
        .choice
        .as_ref()
        .is_some_and(|sender| sender.try_send(choice).is_ok())
}

fn enter_world(login: &mut Login, char_id: u32) {
    if send_choice(login, Choice::Enter(char_id)) {
        login.phase = Phase::Entering;
        login.message = "Entering the world...".to_string();
    }
}

fn create_character(login: &mut Login) {
    if let Some(problem) = login.creation.problem() {
        login.message = problem;
        return;
    }
    if send_choice(login, Choice::Create(Box::new(login.creation.spec()))) {
        login.phase = Phase::Registering;
        login.message = format!("Making {}...", login.creation.name);
    }
}

/// The question before a character is deleted.
fn delete_question(name: &str) -> String {
    format!("Delete {name} for good? Its items, jobs and progress are lost. This cannot be undone.")
}

/// The name of the character that the screen asks to delete.
fn doomed_name(login: &Login) -> Option<String> {
    login
        .doomed
        .and_then(|index| login.characters.get(index))
        .map(|slot| slot.name.clone())
}

fn keep_character(login: &mut Login) {
    login.phase = Phase::Characters;
    login.doomed = None;
    login.message.clear();
}

fn delete_character(login: &mut Login) {
    let Some(slot) = login
        .doomed
        .and_then(|index| login.characters.get(index))
        .cloned()
    else {
        keep_character(login);
        return;
    };
    if send_choice(login, Choice::Delete(slot.char_id)) {
        login.phase = Phase::Deleting;
        login.message = format!("Deleting {}...", slot.name);
    }
}

/// The part of the panel that the phase shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Form,
    Characters,
    Creation,
    Confirm,
}

impl Phase {
    fn part(self) -> Part {
        match self {
            Phase::Form | Phase::Connecting | Phase::InWorld => Part::Form,
            Phase::Characters | Phase::Entering | Phase::Deleting => Part::Characters,
            Phase::Confirming => Part::Confirm,
            Phase::Creating | Phase::Registering => Part::Creation,
        }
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

/// A character of the list and its delete button.
#[derive(Component)]
pub struct CharacterRow(usize);

/// The part of the panel that asks before a character is deleted.
#[derive(Component)]
pub struct ConfirmPart;

#[derive(Component)]
pub struct ConfirmText;

/// The part of the panel that has the choices for a new character.
#[derive(Component)]
pub struct CreationPart;

#[derive(Component)]
pub struct PanelBox;

#[derive(Component)]
pub struct NameText;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginButton {
    SignIn,
    Back,
    Character(usize),
    /// Asks to delete the character of the list.
    Delete(usize),
    ConfirmDelete,
    Keep,
    NewCharacter,
    Create,
    Cancel,
    Pick(Pick, u8),
}

#[derive(Component)]
pub struct CharacterText(usize);

#[derive(Component)]
pub struct LoginMessage;

fn spawn_button(parent: &mut ChildSpawnerCommands, kind: LoginButton, label: &str) {
    let (font, pad_y, pad_x, grow) = match kind {
        LoginButton::Pick(..) => (PICK_FONT_PX, PICK_PAD_PX, PICK_PAD_PX, 1.0),
        LoginButton::Delete(_) => (PICK_FONT_PX, BUTTON_PAD_Y_PX, DELETE_PAD_X_PX, 0.0),
        LoginButton::Character(_) => (BUTTON_FONT_PX, BUTTON_PAD_Y_PX, 0.0, 1.0),
        _ => (BUTTON_FONT_PX, BUTTON_PAD_Y_PX, 0.0, 0.0),
    };
    // Eight races are two even rows of four.
    let basis = match kind {
        LoginButton::Pick(Pick::Race, _) => Val::Percent(RACE_BASIS_PERCENT),
        _ => Val::Auto,
    };
    parent
        .spawn((
            kind,
            Node {
                justify_content: JustifyContent::Center,
                padding: UiRect::axes(Val::Px(pad_x), Val::Px(pad_y)),
                border_radius: BorderRadius::all(Val::Px(FIELD_RADIUS_PX)),
                flex_grow: grow,
                flex_basis: basis,
                ..default()
            },
            BackgroundColor(BUTTON_IDLE),
        ))
        .with_children(|button| {
            let text = (
                Text::new(label),
                text_font(font),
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

fn label(text: &str) -> impl Bundle {
    (
        Text::new(text),
        text_font(LABEL_FONT_PX),
        TextColor(palette::MUTED),
        Pickable::IGNORE,
    )
}

fn input_box() -> impl Bundle {
    (
        Node {
            padding: UiRect::all(Val::Px(FIELD_PAD_PX)),
            border: UiRect::all(Val::Px(FIELD_BORDER_PX)),
            border_radius: BorderRadius::all(Val::Px(FIELD_RADIUS_PX)),
            ..default()
        },
        BackgroundColor(palette::WELL),
        BorderColor::all(FIELD_IDLE),
    )
}

fn row(gap: f32) -> Node {
    Node {
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        column_gap: Val::Px(gap),
        ..default()
    }
}

/// The name, a row of buttons for each choice, the buttons to make the character, and the
/// picture of the character.
fn spawn_creation(panel: &mut ChildSpawnerCommands, picture: Handle<Image>) {
    panel
        .spawn((
            CreationPart,
            Node {
                display: Display::None,
                align_items: AlignItems::Start,
                ..row(PANEL_GAP_PX)
            },
            Pickable::IGNORE,
        ))
        .with_children(|both| {
            both.spawn((
                Node {
                    flex_grow: 1.0,
                    ..column()
                },
                Pickable::IGNORE,
            ))
            .with_children(spawn_choices);
            both.spawn((
                ImageNode::new(picture),
                Node {
                    width: Val::Px(crate::preview::PICTURE_WIDTH_PX as f32),
                    height: Val::Px(crate::preview::PICTURE_HEIGHT_PX as f32),
                    flex_shrink: 0.0,
                    border_radius: BorderRadius::all(Val::Px(FIELD_RADIUS_PX)),
                    ..default()
                },
                Pickable::IGNORE,
            ));
        });
}

fn spawn_choices(part: &mut ChildSpawnerCommands) {
    {
        part.spawn(label("New character: name"));
        part.spawn(input_box())
            .insert(BorderColor::all(palette::EDGE))
            .with_children(|input| {
                input.spawn((
                    NameText,
                    Text::new(""),
                    text_font(FIELD_FONT_PX),
                    TextColor(palette::TEXT),
                    Pickable::IGNORE,
                ));
            });
        for pick in Pick::EACH {
            part.spawn((row(PICK_GAP_PX), Pickable::IGNORE))
                .with_children(|line| {
                    line.spawn((
                        label(pick.label()),
                        Node {
                            width: Val::Px(PICK_LABEL_PX),
                            flex_shrink: 0.0,
                            ..default()
                        },
                    ));
                    line.spawn((
                        Node {
                            flex_grow: 1.0,
                            flex_wrap: FlexWrap::Wrap,
                            column_gap: Val::Px(PICK_GAP_PX),
                            row_gap: Val::Px(PICK_GAP_PX),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|choices| {
                        for (value, words) in pick.options() {
                            spawn_button(choices, LoginButton::Pick(pick, *value), words);
                        }
                    });
                });
        }
        part.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(PANEL_GAP_PX),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|buttons| {
            spawn_button(buttons, LoginButton::Create, "Make the character");
            spawn_button(buttons, LoginButton::Cancel, "Back");
        });
    }
}

pub fn spawn_login(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let picture = crate::preview::spawn_preview(&mut commands, &mut images);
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
                    PanelBox,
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
                                    row.spawn(label(field.label()));
                                    row.spawn((FieldBox(field), input_box())).with_children(
                                        |input| {
                                            input.spawn((
                                                FieldText(field),
                                                Text::new(""),
                                                text_font(FIELD_FONT_PX),
                                                TextColor(palette::TEXT),
                                                Pickable::IGNORE,
                                            ));
                                        },
                                    );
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
                            list.spawn(label("Select a character"));
                            for index in 0..MAX_CHARACTERS {
                                list.spawn((
                                    CharacterRow(index),
                                    Node {
                                        align_items: AlignItems::Stretch,
                                        ..row(PICK_GAP_PX)
                                    },
                                    Pickable::IGNORE,
                                ))
                                .with_children(|line| {
                                    spawn_button(line, LoginButton::Character(index), "");
                                    spawn_button(line, LoginButton::Delete(index), "Delete");
                                });
                            }
                            spawn_button(list, LoginButton::NewCharacter, "New character");
                            spawn_button(list, LoginButton::Back, "Back");
                        });
                    panel
                        .spawn((
                            ConfirmPart,
                            Node {
                                display: Display::None,
                                ..column()
                            },
                            Pickable::IGNORE,
                        ))
                        .with_children(|part| {
                            part.spawn((
                                ConfirmText,
                                Text::new(""),
                                text_font(FIELD_FONT_PX),
                                TextColor(palette::TEXT),
                                Pickable::IGNORE,
                            ));
                            spawn_button(part, LoginButton::ConfirmDelete, "Yes, delete it");
                            spawn_button(part, LoginButton::Keep, "No, keep it");
                        });
                    spawn_creation(panel, picture);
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
    files: Res<GameFiles>,
) {
    let reply = login
        .replies
        .as_ref()
        .and_then(|replies| replies.lock().ok()?.try_recv().ok());
    match reply {
        None => {}
        Some(Reply::Failed(message)) => back_to_form(&mut login, message),
        Some(Reply::Created(result)) => {
            login.created = Some(result);
            start_sign_in(&mut login, &runtime, &files);
            login.phase = Phase::Registering;
            login.message = "Loading the characters again...".to_string();
        }
        Some(Reply::Deleted(result)) => {
            let name = doomed_name(&login).unwrap_or_default();
            login.deleted = Some(result.map(|()| name));
            login.doomed = None;
            start_sign_in(&mut login, &runtime, &files);
            login.phase = Phase::Deleting;
            login.message = "Loading the characters again...".to_string();
        }
        Some(Reply::Characters(characters)) => {
            let wanted = login.auto_character.take();
            login.characters = characters;
            login.phase = Phase::Characters;
            login.message.clear();
            if let Some(deleted) = login.deleted.take() {
                login.message = match deleted {
                    Ok(name) => format!("{name} was deleted."),
                    Err(problem) => problem,
                };
            } else if let Some(created) = login.created.take() {
                match created {
                    Ok(name) => {
                        login.message = format!("{name} is ready. Select it to enter the world.");
                        login.creation = Creation::default();
                    }
                    Err(problem) => {
                        login.phase = Phase::Creating;
                        login.message = problem;
                    }
                }
            } else if let Some(name) = wanted {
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

/// The keys type the name of the new character.
fn name_keys(keys: &mut MessageReader<KeyboardInput>, login: &mut Login) {
    for key in keys.read().filter(|key| key.state.is_pressed()) {
        match &key.logical_key {
            Key::Enter => {
                create_character(login);
                break;
            }
            Key::Escape => {
                login.phase = Phase::Characters;
                login.message.clear();
                break;
            }
            Key::Backspace => {
                login.creation.name.pop();
            }
            Key::Character(s) => {
                for letter in s.chars() {
                    login.creation.type_letter(letter);
                }
            }
            _ => {}
        }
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
        (Phase::Characters, Some(LoginButton::Delete(index))) => {
            if index < login.characters.len() {
                login.doomed = Some(index);
                login.phase = Phase::Confirming;
                login.message.clear();
            }
        }
        (Phase::Confirming, Some(LoginButton::ConfirmDelete)) => delete_character(&mut login),
        (Phase::Confirming, Some(LoginButton::Keep)) => keep_character(&mut login),
        (Phase::Characters, Some(LoginButton::NewCharacter)) => {
            login.phase = Phase::Creating;
            login.message.clear();
        }
        (Phase::Creating, Some(LoginButton::Pick(pick, value))) => login.creation.set(pick, value),
        (Phase::Creating, Some(LoginButton::Create)) => create_character(&mut login),
        (Phase::Creating, Some(LoginButton::Cancel)) => {
            login.phase = Phase::Characters;
            login.message.clear();
        }
        _ => {}
    }
    if login.phase == Phase::Creating {
        name_keys(&mut keys, &mut login);
        return;
    }
    if login.phase == Phase::Confirming {
        let escape = keys
            .read()
            .any(|key| key.state.is_pressed() && key.logical_key == Key::Escape);
        if escape {
            keep_character(&mut login);
        }
        return;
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
        Query<&mut Node, With<CreationPart>>,
        Query<&mut Node, With<PanelBox>>,
        Query<(&CharacterRow, &mut Node)>,
        Query<&mut Node, With<ConfirmPart>>,
    )>,
    mut texts: ParamSet<(
        Query<(&FieldText, &mut Text)>,
        Query<(&CharacterText, &mut Text)>,
        Query<&mut Text, With<LoginMessage>>,
        Query<&mut Text, With<NameText>>,
        Query<&mut Text, With<ConfirmText>>,
    )>,
    mut boxes: Query<(&FieldBox, &mut BorderColor)>,
) {
    if let Ok(mut screen) = nodes.p0().single_mut() {
        set_display(&mut screen, shown(login.phase != Phase::InWorld));
    }
    if login.phase == Phase::InWorld {
        return;
    }
    let part = login.phase.part();
    if let Ok(mut node) = nodes.p1().single_mut() {
        set_display(&mut node, shown(part == Part::Form));
    }
    if let Ok(mut node) = nodes.p2().single_mut() {
        set_display(&mut node, shown(part == Part::Characters));
    }
    if let Ok(mut node) = nodes.p4().single_mut() {
        set_display(&mut node, shown(part == Part::Creation));
    }
    if let Ok(mut node) = nodes.p7().single_mut() {
        set_display(&mut node, shown(part == Part::Confirm));
    }
    for (row, mut node) in &mut nodes.p6() {
        set_display(&mut node, shown(row.0 < login.characters.len()));
    }
    if let Ok(mut node) = nodes.p5().single_mut() {
        let width = Val::Px(if part == Part::Creation {
            CREATION_WIDTH_PX
        } else {
            PANEL_WIDTH_PX
        });
        if node.width != width {
            node.width = width;
        }
    }
    for (entity, button, _, mut fill) in &mut nodes.p3() {
        let picked = matches!(button, LoginButton::Pick(pick, value)
            if login.creation.value(*pick) == *value);
        let wanted = if under.0.contains(&entity) {
            BUTTON_HOVER
        } else if picked {
            BUTTON_PICKED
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
    if let Ok(mut text) = texts.p4().single_mut() {
        set_text(
            &mut text,
            doomed_name(&login)
                .map(|name| delete_question(&name))
                .unwrap_or_default(),
        );
    }
    if let Ok(mut text) = texts.p3().single_mut() {
        let caret = if login.phase == Phase::Creating {
            CARET
        } else {
            ""
        };
        set_text(&mut text, format!("{}{caret}", login.creation.name));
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
    fn the_delete_question_names_the_character_and_warns() {
        let question = delete_question("Liraleth");
        assert!(question.starts_with("Delete Liraleth for good?"));
        assert!(question.contains("cannot be undone"));
    }

    #[test]
    fn keep_and_escape_leave_the_character() {
        let mut login = Login {
            phase: Phase::Confirming,
            doomed: Some(0),
            ..default()
        };
        keep_character(&mut login);
        assert_eq!(login.phase, Phase::Characters);
        assert_eq!(login.doomed, None);
        assert_eq!(Phase::Confirming.part(), Part::Confirm);
        assert_eq!(Phase::Deleting.part(), Part::Characters);
    }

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
