//! The chat window: the log, its tabs and the chat line. Tier: client-only.
//!
//! The rows of the log are made one time and each row changes its text in its
//! place. The chat line takes the keyboard only while the player types in it.
//! A line that starts with `/` goes to the command parser of the engine.

use bevy::ecs::system::SystemParam;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use kuluu::view_native::command_surface::CommandSurface;
use kuluu::view_native::input::CommandTx;
use kuluu::view_native::slash_commands::{parse_slash, SlashOutcome};
use kuluu_render::fishing_spot::FishingSpot;
use kuluu_render::hud::action_bar::{ActionBar, SlotAction};
use kuluu_render::hud::chat_panel::{channel_color, format_chat_line};
use kuluu_render::hud::style::text_font;
use kuluu_render::snapshot::{rendered_chat, system_chat_line};
use kuluu_render::{MousePointer, SceneState, Target};
use kuluu_session::state::AgentCommand;
use kuluu_snapshot::{ChatChannel, ChatLine, ReactorGoal};

use crate::sets::{MacroRun, GEAR_PREFIX, MACRO_PREFIX};
use crate::ui::{palette, Movable, TextFocus, UiBlock, UnderPointer};

const WINDOW_WIDTH_PX: f32 = 520.0;
const WINDOW_HEIGHT_PX: f32 = 250.0;
const WINDOW_EDGE_GAP_PX: f32 = 16.0;
const WINDOW_PAD_PX: f32 = 6.0;
const WINDOW_GAP_PX: f32 = 4.0;
const WINDOW_BORDER_PX: f32 = 1.0;
const WINDOW_RADIUS_PX: f32 = 6.0;
const TAB_FONT_PX: f32 = 12.0;
const TAB_PAD_X_PX: f32 = 10.0;
const TAB_PAD_Y_PX: f32 = 3.0;
const TAB_GAP_PX: f32 = 4.0;
const TAB_RADIUS_PX: f32 = 4.0;
const LINE_FONT_PX: f32 = 14.0;
const LINE_GAP_PX: f32 = 1.0;
const INPUT_PAD_PX: f32 = 5.0;
const INPUT_RADIUS_PX: f32 = 4.0;
const PERCENT_FULL: f32 = 100.0;
/// The log has this many rows. More rows than the window can show at one time.
const LOG_ROWS: usize = 40;
/// One step of the wheel moves the log by this many lines.
const WHEEL_LINES: usize = 3;
/// The chat line does not take more characters than this.
const INPUT_MAX_CHARS: usize = 120;
/// The chat kind of the Say channel on the wire.
const CHAT_KIND_SAY: u8 = 0;
const CARET: &str = "_";
/// The command of the companion experiment that takes control of the targeted player.
const SWAP_COMMAND: &str = "/swap";
const HINT: &str = "Press Space or Enter to chat, / for a command";
const TAB_IDLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.06);
const TAB_ACTIVE: Color = Color::srgba(0.71, 0.64, 0.48, 0.35);

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChatTab {
    /// Each line that is not a battle line.
    #[default]
    General,
    Battle,
    All,
}

impl ChatTab {
    const EACH: [ChatTab; 3] = [ChatTab::General, ChatTab::Battle, ChatTab::All];

    fn label(self) -> &'static str {
        match self {
            ChatTab::General => "General",
            ChatTab::Battle => "Battle",
            ChatTab::All => "All",
        }
    }

    fn shows(self, channel: ChatChannel) -> bool {
        match (self, channel) {
            (_, ChatChannel::Debug) => false,
            (ChatTab::All, _) => true,
            (ChatTab::Battle, channel) => channel == ChatChannel::Battle,
            (ChatTab::General, channel) => channel != ChatChannel::Battle,
        }
    }
}

/// The channel that a line with no command goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SendTo {
    #[default]
    Say,
    Party,
    Linkshell,
    Shout,
}

impl SendTo {
    fn label(self) -> &'static str {
        match self {
            SendTo::Say => "Say",
            SendTo::Party => "Party",
            SendTo::Linkshell => "Linkshell",
            SendTo::Shout => "Shout",
        }
    }

    fn next(self) -> Self {
        match self {
            SendTo::Say => SendTo::Party,
            SendTo::Party => SendTo::Linkshell,
            SendTo::Linkshell => SendTo::Shout,
            SendTo::Shout => SendTo::Say,
        }
    }

    fn channel(self) -> ChatChannel {
        match self {
            SendTo::Say => ChatChannel::Say,
            SendTo::Party => ChatChannel::Party,
            SendTo::Linkshell => ChatChannel::Linkshell,
            SendTo::Shout => ChatChannel::Shout,
        }
    }

    /// The line that the engine gets for the text of the player. A line that starts with a
    /// slash is a command and does not go to a channel.
    fn line(self, typed: &str) -> String {
        let command = match self {
            _ if typed.starts_with('/') => return typed.to_string(),
            SendTo::Say => return typed.to_string(),
            SendTo::Party => "party",
            SendTo::Linkshell => "linkshell",
            SendTo::Shout => "shout",
        };
        format!("/{command} {typed}")
    }
}

/// The state of the chat window.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct Chat {
    pub tab: ChatTab,
    pub send_to: SendTo,
    /// The log is this many lines up from its newest line.
    pub scroll: usize,
    pub input: String,
}

/// The command table of the installed game.
#[derive(Resource)]
pub struct SlashTable(pub CommandSurface);

#[derive(Component)]
pub struct ChatWindow;

/// A row of the log. Row 0 is at the bottom.
#[derive(Component)]
pub struct ChatRow(usize);

#[derive(Component)]
pub struct ChatInputBox;

/// The button that shows the channel of the chat line. A click goes to the next channel.
#[derive(Component)]
pub struct ChannelButton;

#[derive(Component)]
pub struct ChannelText;

#[derive(Component)]
pub struct ChatInputText;

pub fn spawn_chat_window(mut commands: Commands) {
    let home = Vec2::new(WINDOW_EDGE_GAP_PX, -(WINDOW_HEIGHT_PX + WINDOW_EDGE_GAP_PX));
    commands
        .spawn((
            ChatWindow,
            UiBlock,
            Movable::at("chat", home),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Percent(PERCENT_FULL),
                margin: UiRect {
                    left: Val::Px(home.x),
                    top: Val::Px(home.y),
                    ..default()
                },
                width: Val::Px(WINDOW_WIDTH_PX),
                height: Val::Px(WINDOW_HEIGHT_PX),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(WINDOW_GAP_PX),
                padding: UiRect::all(Val::Px(WINDOW_PAD_PX)),
                border: UiRect::all(Val::Px(WINDOW_BORDER_PX)),
                border_radius: BorderRadius::all(Val::Px(WINDOW_RADIUS_PX)),
                ..default()
            },
            BackgroundColor(palette::PANEL),
            BorderColor::all(palette::EDGE),
        ))
        .with_children(|window| {
            window
                .spawn((
                    Node {
                        column_gap: Val::Px(TAB_GAP_PX),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|tabs| {
                    for tab in ChatTab::EACH {
                        tabs.spawn((
                            tab,
                            Node {
                                padding: UiRect::axes(Val::Px(TAB_PAD_X_PX), Val::Px(TAB_PAD_Y_PX)),
                                border_radius: BorderRadius::all(Val::Px(TAB_RADIUS_PX)),
                                ..default()
                            },
                            BackgroundColor(TAB_IDLE),
                        ))
                        .with_children(|button| {
                            button.spawn((
                                Text::new(tab.label()),
                                text_font(TAB_FONT_PX),
                                TextColor(palette::TEXT),
                                Pickable::IGNORE,
                            ));
                        });
                    }
                });
            window
                .spawn((
                    Node {
                        flex_grow: 1.0,
                        flex_basis: Val::Px(0.0),
                        min_height: Val::Px(0.0),
                        flex_direction: FlexDirection::ColumnReverse,
                        row_gap: Val::Px(LINE_GAP_PX),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|log| {
                    for row in 0..LOG_ROWS {
                        log.spawn((
                            ChatRow(row),
                            Text::new(""),
                            text_font(LINE_FONT_PX),
                            TextColor(palette::TEXT),
                            Node {
                                flex_shrink: 0.0,
                                ..default()
                            },
                            Pickable::IGNORE,
                        ));
                    }
                });
            window
                .spawn((
                    Node {
                        column_gap: Val::Px(TAB_GAP_PX),
                        align_items: AlignItems::Stretch,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|line| {
                    line.spawn((
                        ChannelButton,
                        Node {
                            padding: UiRect::axes(Val::Px(TAB_PAD_X_PX), Val::Px(INPUT_PAD_PX)),
                            border_radius: BorderRadius::all(Val::Px(INPUT_RADIUS_PX)),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        BackgroundColor(TAB_IDLE),
                    ))
                    .with_children(|button| {
                        button.spawn((
                            ChannelText,
                            Text::new(SendTo::default().label()),
                            text_font(LINE_FONT_PX),
                            TextColor(palette::TEXT),
                            Pickable::IGNORE,
                        ));
                    });
                    line.spawn((
                        ChatInputBox,
                        Node {
                            flex_grow: 1.0,
                            flex_basis: Val::Px(0.0),
                            padding: UiRect::all(Val::Px(INPUT_PAD_PX)),
                            border_radius: BorderRadius::all(Val::Px(INPUT_RADIUS_PX)),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(palette::WELL),
                    ))
                    .with_children(|input| {
                        input.spawn((
                            ChatInputText,
                            Text::new(HINT),
                            text_font(LINE_FONT_PX),
                            TextColor(palette::MUTED),
                            Pickable::IGNORE,
                        ));
                    });
                });
        });
}

/// The start of the sender of a tell that the player sent.
const SENT_TO: &str = "To ";

/// The name of a character has one capital letter, the first one.
fn name_of(typed: &str) -> String {
    let lower = typed.to_lowercase();
    let mut letters = lower.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

/// The engine shows a tell that the player sent and a tell to the player in the same way.
fn line_text(line: &ChatLine) -> String {
    match line.channel {
        ChatChannel::Tell if line.sender.starts_with(SENT_TO) => {
            format!("{}: {}", line.sender, line.text)
        }
        ChatChannel::Tell => format!("From {}: {}", line.sender, line.text),
        _ => format_chat_line(line.channel, &line.sender, &line.text),
    }
}

fn echo(scene: &mut SceneState, channel: ChatChannel, sender: String, text: String) {
    scene.push_local_toast(ChatLine {
        spans: Vec::new(),
        channel,
        sender,
        text,
        server_ts: 0,
        local_seq: 0,
    });
}

/// The channel of a chat kind on the wire, for the line that the player sees at once.
fn channel_of_kind(kind: u8) -> ChatChannel {
    match kind {
        0 => ChatChannel::Say,
        1 => ChatChannel::Shout,
        4 => ChatChannel::Party,
        5 => ChatChannel::Linkshell,
        0x1A => ChatChannel::Yell,
        k if k == ffxi_proto::map::chat_kind::EMOTION => ChatChannel::Emote,
        _ => ChatChannel::Other,
    }
}

fn send(scene: &mut SceneState, cmd_tx: &CommandTx, command: AgentCommand) {
    let own_name = || scene.snapshot.char_name.clone().unwrap_or_default();
    match &command {
        AgentCommand::Chat { kind, text } => {
            let sender = own_name();
            echo(scene, channel_of_kind(*kind), sender, text.clone());
        }
        AgentCommand::Tell { to, text } => {
            echo(
                scene,
                ChatChannel::Tell,
                format!("{SENT_TO}{}", name_of(to)),
                text.clone(),
            );
        }
        _ => {}
    }
    if let Err(err) = cmd_tx.0.try_send(command) {
        scene.push_local_toast(system_chat_line(format!("The command was not sent: {err}")));
    }
}

/// Runs a line as if the player typed it in the chat line.
#[derive(SystemParam)]
pub struct Commander<'w> {
    pub scene: ResMut<'w, SceneState>,
    pub target: ResMut<'w, Target>,
    pub bar: ResMut<'w, ActionBar>,
    cmd_tx: Option<Res<'w, CommandTx>>,
    table: Res<'w, SlashTable>,
    fishing: Res<'w, FishingSpot>,
    exit: MessageWriter<'w, AppExit>,
    pub macros: ResMut<'w, MacroRun>,
}

impl Commander<'_> {
    pub fn system_line(&mut self, text: String) {
        self.scene.push_local_toast(system_chat_line(text));
    }

    /// Sends one command to the server.
    pub fn command(&mut self, command: AgentCommand) {
        if let Some(cmd_tx) = self.cmd_tx.as_deref() {
            send(&mut self.scene, cmd_tx, command);
        }
    }

    pub fn run(&mut self, line: &str) {
        if line.starts_with(MACRO_PREFIX) || line.starts_with(GEAR_PREFIX) {
            self.macros.ask = Some(line.to_string());
            return;
        }
        let Some(cmd_tx) = self.cmd_tx.as_deref() else {
            return;
        };
        let scene = &mut *self.scene;
        if !line.starts_with('/') {
            send(
                scene,
                cmd_tx,
                AgentCommand::Chat {
                    kind: CHAT_KIND_SAY,
                    text: line.to_string(),
                },
            );
            return;
        }
        if let Some(rest) = line.strip_prefix(SWAP_COMMAND) {
            // The companion experiment: take control of the targeted player.
            let snap = &scene.snapshot;
            let target = self
                .target
                .id
                .and_then(|id| snap.entities.iter().find(|e| e.id == id))
                .filter(|e| e.kind == kuluu_snapshot::EntityKind::Pc);
            match target {
                Some(entity) => {
                    let typed = rest.trim();
                    let name = if typed.is_empty() {
                        entity.name.clone().unwrap_or_default()
                    } else {
                        typed.to_string()
                    };
                    send(
                        scene,
                        cmd_tx,
                        AgentCommand::SwapControl {
                            char_id: entity.id,
                            name,
                        },
                    );
                }
                None => scene
                    .push_local_toast(system_chat_line("Target your companion first.".to_string())),
            }
            return;
        }
        let snap = &scene.snapshot;
        let battle_target = match snap.current_goal {
            Some(ReactorGoal::Engaged { target_id, .. }) => Some(target_id),
            _ => None,
        };
        let outcome = parse_slash(
            line,
            &self.table.0,
            &snap.entities,
            snap.self_pos.pos,
            self.target.id,
            snap.zone_id,
            snap.self_char_id,
            &snap.party,
            self.fishing.0,
            battle_target,
            snap.self_pet_targid,
        );
        match outcome {
            SlashOutcome::Command(command) => send(scene, cmd_tx, command),
            SlashOutcome::Commands(commands) => {
                for command in commands {
                    send(scene, cmd_tx, command);
                }
            }
            SlashOutcome::SetTarget(id) => {
                if self.target.id != id {
                    self.target.id = id;
                }
            }
            SlashOutcome::SetBarSlot { slot, line } => {
                if let Some(place) = self.bar.slots.get_mut(slot) {
                    *place = line.map(SlotAction::Command);
                }
            }
            SlashOutcome::SystemMessage(text) => scene.push_local_toast(system_chat_line(text)),
            SlashOutcome::Quit => {
                let _ = cmd_tx.0.try_send(AgentCommand::Disconnect);
                self.exit.write_default();
            }
            _ => scene.push_local_toast(system_chat_line(
                "Arkanum does not have that command yet.".to_string(),
            )),
        }
    }
}

/// Opens the chat line, puts the typed keys in it, and sends the line.
pub fn chat_input_system(
    mut keys: MessageReader<KeyboardInput>,
    buttons: Res<ButtonInput<MouseButton>>,
    under: Res<UnderPointer>,
    input_boxes: Query<(), With<ChatInputBox>>,
    mut commander: Commander,
    mut chat: ResMut<Chat>,
    mut focus: ResMut<TextFocus>,
) {
    if focus.closed_this_frame {
        focus.closed_this_frame = false;
    }
    if focus.in_window {
        keys.clear();
        return;
    }
    let clicked_box = buttons.just_released(MouseButton::Left)
        && under.0.iter().any(|entity| input_boxes.contains(*entity));
    if clicked_box && !focus.active {
        focus.active = true;
    }
    // In a conversation, Space and Enter go to the next line. They do not open the chat line.
    let in_conversation = commander.scene.snapshot.dialog.is_some();
    for key in keys.read() {
        if !key.state.is_pressed() {
            continue;
        }
        if !focus.active {
            // The key that opens the chat line is not a character of the line.
            match &key.logical_key {
                Key::Space | Key::Enter if !key.repeat && !in_conversation => focus.active = true,
                Key::Character(s) if s.as_str() == "/" && !key.repeat && !in_conversation => {
                    focus.active = true;
                    chat.input.push('/');
                }
                _ => {}
            }
            continue;
        }
        match &key.logical_key {
            Key::Escape => {
                chat.input.clear();
                *focus = TextFocus {
                    closed_this_frame: true,
                    ..default()
                };
            }
            Key::Enter => {
                let line = std::mem::take(&mut chat.input);
                let line = line.trim();
                if !line.is_empty() {
                    commander.run(&chat.send_to.line(line));
                    chat.scroll = 0;
                }
                *focus = TextFocus {
                    closed_this_frame: true,
                    ..default()
                };
            }
            Key::Backspace => {
                chat.input.pop();
            }
            Key::Space => push_char(&mut chat.input, ' '),
            Key::Character(s) => {
                for c in s.chars().filter(|c| !c.is_control()) {
                    push_char(&mut chat.input, c);
                }
            }
            _ => {}
        }
    }
}

fn push_char(input: &mut String, c: char) {
    if input.chars().count() < INPUT_MAX_CHARS {
        input.push(c);
    }
}

/// The wheel moves the log, and a click on a tab selects it.
pub fn chat_pointer_system(
    pointer: Res<MousePointer>,
    buttons: Res<ButtonInput<MouseButton>>,
    under: Res<UnderPointer>,
    windows: Query<(), With<ChatWindow>>,
    tabs: Query<&ChatTab>,
    channel_buttons: Query<(), With<ChannelButton>>,
    mut chat: ResMut<Chat>,
) {
    let on_window = under.0.iter().any(|entity| windows.contains(*entity));
    if !on_window {
        return;
    }
    if pointer.wheel > 0.0 {
        chat.scroll = chat.scroll.saturating_add(WHEEL_LINES);
    } else if pointer.wheel < 0.0 {
        chat.scroll = chat.scroll.saturating_sub(WHEEL_LINES);
    }
    if buttons.just_released(MouseButton::Left) {
        let clicked = under.0.iter().find_map(|entity| tabs.get(*entity).ok());
        if let Some(tab) = clicked {
            if chat.tab != *tab {
                chat.tab = *tab;
                chat.scroll = 0;
            }
        }
        if under
            .0
            .iter()
            .any(|entity| channel_buttons.contains(*entity))
        {
            chat.send_to = chat.send_to.next();
        }
    }
}

/// The line that row `row` shows, when the log has `count` lines and is `scroll` lines up.
fn line_for_row(count: usize, scroll: usize, row: usize) -> Option<usize> {
    count.checked_sub(1 + scroll + row)
}

#[allow(clippy::type_complexity)]
pub fn update_chat_window(
    scene: Res<SceneState>,
    focus: Res<TextFocus>,
    mut chat: ResMut<Chat>,
    mut rows: Query<
        (&ChatRow, &mut Text, &mut TextColor),
        (Without<ChatInputText>, Without<ChannelText>),
    >,
    mut input: Query<(&mut Text, &mut TextColor), (With<ChatInputText>, Without<ChannelText>)>,
    mut channel: Query<(&mut Text, &mut TextColor), With<ChannelText>>,
    mut tabs: Query<(&ChatTab, &mut BackgroundColor)>,
) {
    if let Ok((mut text, mut colour)) = channel.single_mut() {
        let (label, wanted) = (chat.send_to.label(), channel_color(chat.send_to.channel()));
        if text.0 != label {
            text.0 = label.to_string();
        }
        if colour.0 != wanted {
            colour.0 = wanted;
        }
    }
    let tab = chat.tab;
    let lines: Vec<&ChatLine> = rendered_chat(&scene)
        .into_iter()
        .filter(|line| tab.shows(line.channel))
        .collect();
    let last_scroll = lines.len().saturating_sub(1);
    if chat.scroll > last_scroll {
        chat.scroll = last_scroll;
    }
    for (row, mut text, mut colour) in &mut rows {
        let line = line_for_row(lines.len(), chat.scroll, row.0).map(|at| lines[at]);
        let (value, wanted) = match line {
            Some(line) => (line_text(line), channel_color(line.channel)),
            None => (String::new(), palette::TEXT),
        };
        if text.0 != value {
            text.0 = value;
        }
        if colour.0 != wanted {
            colour.0 = wanted;
        }
    }
    if let Ok((mut text, mut colour)) = input.single_mut() {
        let (value, wanted) = if focus.active && !focus.in_window {
            (format!("{}{CARET}", chat.input), palette::TEXT)
        } else {
            (HINT.to_string(), palette::MUTED)
        };
        if text.0 != value {
            text.0 = value;
        }
        if colour.0 != wanted {
            colour.0 = wanted;
        }
    }
    for (button, mut background) in &mut tabs {
        let wanted = if *button == tab { TAB_ACTIVE } else { TAB_IDLE };
        if background.0 != wanted {
            background.0 = wanted;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_goes_to_the_channel_and_a_command_does_not() {
        assert_eq!(SendTo::Say.line("hello"), "hello");
        assert_eq!(SendTo::Party.line("hello"), "/party hello");
        assert_eq!(SendTo::Shout.line("/heal"), "/heal");
        let mut channel = SendTo::Say;
        for _ in 0..4 {
            channel = channel.next();
        }
        assert_eq!(
            channel,
            SendTo::Say,
            "the button comes back to the first channel"
        );
    }

    #[test]
    fn the_bottom_row_shows_the_newest_line_and_scroll_moves_up() {
        assert_eq!(line_for_row(10, 0, 0), Some(9));
        assert_eq!(line_for_row(10, 0, 9), Some(0));
        assert_eq!(line_for_row(10, 0, 10), None);
        assert_eq!(line_for_row(10, 3, 0), Some(6));
        assert_eq!(line_for_row(0, 0, 0), None);
    }

    #[test]
    fn a_tell_says_who_sent_it() {
        let mut line = ChatLine {
            spans: Vec::new(),
            channel: ChatChannel::Tell,
            sender: "Embers".into(),
            text: "hi".into(),
            server_ts: 0,
            local_seq: 0,
        };
        assert_eq!(line_text(&line), "From Embers: hi");
        line.sender = format!("{SENT_TO}Embers");
        assert_eq!(line_text(&line), "To Embers: hi");
        assert_eq!(name_of("volGATH"), "Volgath");
    }

    #[test]
    fn each_tab_shows_its_channels() {
        assert!(ChatTab::General.shows(ChatChannel::Say));
        assert!(!ChatTab::General.shows(ChatChannel::Battle));
        assert!(ChatTab::Battle.shows(ChatChannel::Battle));
        assert!(!ChatTab::Battle.shows(ChatChannel::Tell));
        assert!(ChatTab::All.shows(ChatChannel::Battle));
        assert!(!ChatTab::All.shows(ChatChannel::Debug));
    }
}
