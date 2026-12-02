//! The conversation box: what an NPC says, and the replies of the player. Tier: client-only.
//!
//! The box is at the bottom of the screen with the name of the speaker on a
//! plate. A click on the box, Space or Enter goes to the next line. The
//! replies are buttons over the box, and each has a number key. Some
//! conversations take a typed line. Each command that this module sends is one
//! that the engine already sends.

use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use kuluu::view_native::input::CommandTx;
use kuluu_render::hud::style::text_font;
use kuluu_render::{MousePointer, SceneState};
use kuluu_session::state::AgentCommand;
use kuluu_snapshot::{DialogState, SceneSnapshot};

use crate::portrait::{spawn_portrait_camera, Portrait};
use crate::ui::{palette, TextFocus, UiBlock, UnderPointer};

const BOX_WIDTH_PX: f32 = 760.0;
const BOX_MIN_HEIGHT_PX: f32 = 96.0;
/// The box is this far over the bottom of the screen, so that it is over the action bar.
const BOX_BOTTOM_PX: f32 = 96.0;
const BOX_PAD_X_PX: f32 = 22.0;
const BOX_PAD_TOP_PX: f32 = 20.0;
const BOX_PAD_BOTTOM_PX: f32 = 12.0;
const BOX_GAP_PX: f32 = 8.0;
const BOX_BORDER_PX: f32 = 1.0;
const BOX_RADIUS_PX: f32 = 8.0;
const PLATE_LEFT_PX: f32 = 18.0;
const PLATE_RISE_PX: f32 = 15.0;
const PLATE_PAD_X_PX: f32 = 14.0;
const PLATE_PAD_Y_PX: f32 = 3.0;
const PLATE_RADIUS_PX: f32 = 5.0;
const NAME_FONT_PX: f32 = 15.0;
const BODY_FONT_PX: f32 = 17.0;
const HINT_FONT_PX: f32 = 11.0;
const REPLY_FONT_PX: f32 = 15.0;
const REPLY_GAP_PX: f32 = 4.0;
const REPLY_PAD_X_PX: f32 = 14.0;
const REPLY_PAD_Y_PX: f32 = 5.0;
const REPLY_MIN_WIDTH_PX: f32 = 260.0;
const REPLY_RADIUS_PX: f32 = 5.0;
const REPLIES_RISE_PX: f32 = 10.0;
const PORTRAIT_PX: f32 = 176.0;
const PORTRAIT_RIGHT_PX: f32 = 14.0;
const PORTRAIT_BOTTOM_PX: f32 = 12.0;
const PORTRAIT_BORDER_PX: f32 = 2.0;
const PERCENT_FULL: f32 = 100.0;
const HALF_PERCENT: f32 = 50.0;
/// The box shows not more replies than this.
const MAX_REPLIES: usize = 16;
/// The typed line does not take more characters than this.
const ENTRY_MAX_CHARS: usize = 60;
/// The choice that goes to the server for a line with no replies.
const NEXT_LINE_CHOICE: u32 = 0;
const CARET: &str = "_";
const NEXT_HINT: &str = "Click, Space or Enter for the next line";
const ENTRY_HINT: &str = "Enter sends the line. Escape goes back.";
const REPLY_HINT: &str = "Click a reply or press its number";
const LOCKED_HINT: &str = "You can not leave this conversation yet";
/// The box says that the player can not leave for this time.
const REFUSED_SECS: f64 = 2.5;
const ENTRY_PROMPT: &str = "Enter a name.";
const PLATE: Color = Color::srgb(0.16, 0.15, 0.13);
const REPLY: Color = Color::srgba(0.09, 0.10, 0.12, 0.94);
const REPLY_HOVER: Color = Color::srgb(0.30, 0.27, 0.20);
const REPLY_KEYS: [KeyCode; 9] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

/// The line that the player types for a conversation that asks for one.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct Dialogue {
    pub entry: String,
    /// The box says that the player can not leave, until this time.
    pub refused_until: f64,
}

#[derive(Component)]
pub struct DialogueBox;

#[derive(Component)]
pub struct SpeakerPlate;

#[derive(Component)]
pub struct SpeakerName;

#[derive(Component)]
pub struct DialogueBody;

#[derive(Component)]
pub struct DialogueHint;

#[derive(Component)]
pub struct ReplyButton(usize);

#[derive(Component)]
pub struct ReplyText(usize);

/// The part of the box that holds the replies.
#[derive(Component)]
pub struct ReplyStack;

/// The frame of the portrait of the speaker.
#[derive(Component)]
pub struct PortraitFrame;

pub fn spawn_dialogue(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let picture = spawn_portrait_camera(&mut commands, &mut images);
    commands
        .spawn((
            DialogueBox,
            UiBlock,
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                left: Val::Percent(HALF_PERCENT),
                bottom: Val::Px(BOX_BOTTOM_PX),
                margin: UiRect::left(Val::Px(-BOX_WIDTH_PX / 2.0)),
                width: Val::Px(BOX_WIDTH_PX),
                min_height: Val::Px(BOX_MIN_HEIGHT_PX),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::SpaceBetween,
                row_gap: Val::Px(BOX_GAP_PX),
                padding: UiRect {
                    left: Val::Px(BOX_PAD_X_PX),
                    right: Val::Px(BOX_PAD_X_PX),
                    top: Val::Px(BOX_PAD_TOP_PX),
                    bottom: Val::Px(BOX_PAD_BOTTOM_PX),
                },
                border: UiRect::all(Val::Px(BOX_BORDER_PX)),
                border_radius: BorderRadius::all(Val::Px(BOX_RADIUS_PX)),
                ..default()
            },
            BackgroundColor(palette::PANEL),
            BorderColor::all(palette::EDGE),
            GlobalZIndex(2),
        ))
        .with_children(|frame| {
            frame
                .spawn((
                    PortraitFrame,
                    Node {
                        display: Display::None,
                        position_type: PositionType::Absolute,
                        right: Val::Px(PORTRAIT_RIGHT_PX),
                        bottom: Val::Px(PORTRAIT_BOTTOM_PX),
                        width: Val::Px(PORTRAIT_PX),
                        height: Val::Px(PORTRAIT_PX),
                        border: UiRect::all(Val::Px(PORTRAIT_BORDER_PX)),
                        border_radius: BorderRadius::all(Val::Px(BOX_RADIUS_PX)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(PLATE),
                    BorderColor::all(palette::EDGE),
                    Pickable::IGNORE,
                ))
                .with_children(|portrait| {
                    portrait.spawn((
                        ImageNode::new(picture),
                        Node {
                            width: Val::Percent(PERCENT_FULL),
                            height: Val::Percent(PERCENT_FULL),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                });
            frame
                .spawn((
                    SpeakerPlate,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(PLATE_LEFT_PX),
                        top: Val::Px(-PLATE_RISE_PX),
                        padding: UiRect::axes(Val::Px(PLATE_PAD_X_PX), Val::Px(PLATE_PAD_Y_PX)),
                        border: UiRect::all(Val::Px(BOX_BORDER_PX)),
                        border_radius: BorderRadius::all(Val::Px(PLATE_RADIUS_PX)),
                        ..default()
                    },
                    BackgroundColor(PLATE),
                    BorderColor::all(palette::EDGE),
                    Pickable::IGNORE,
                ))
                .with_children(|plate| {
                    plate.spawn((
                        SpeakerName,
                        Text::new(""),
                        text_font(NAME_FONT_PX),
                        TextColor(palette::NOTICE),
                        Pickable::IGNORE,
                    ));
                });
            frame.spawn((
                DialogueBody,
                Text::new(""),
                text_font(BODY_FONT_PX),
                TextColor(palette::TEXT),
                Pickable::IGNORE,
            ));
            frame
                .spawn((
                    Node {
                        justify_content: JustifyContent::FlexEnd,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|row| {
                    row.spawn((
                        DialogueHint,
                        Text::new(""),
                        text_font(HINT_FONT_PX),
                        TextColor(palette::MUTED),
                        Pickable::IGNORE,
                    ));
                });
            frame
                .spawn((
                    ReplyStack,
                    Node {
                        position_type: PositionType::Absolute,
                        right: Val::Px(0.0),
                        bottom: Val::Percent(PERCENT_FULL),
                        margin: UiRect::bottom(Val::Px(REPLIES_RISE_PX)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Stretch,
                        row_gap: Val::Px(REPLY_GAP_PX),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|replies| {
                    for index in 0..MAX_REPLIES {
                        replies
                            .spawn((
                                ReplyButton(index),
                                Node {
                                    display: Display::None,
                                    min_width: Val::Px(REPLY_MIN_WIDTH_PX),
                                    padding: UiRect::axes(
                                        Val::Px(REPLY_PAD_X_PX),
                                        Val::Px(REPLY_PAD_Y_PX),
                                    ),
                                    border: UiRect::all(Val::Px(BOX_BORDER_PX)),
                                    border_radius: BorderRadius::all(Val::Px(REPLY_RADIUS_PX)),
                                    ..default()
                                },
                                BackgroundColor(REPLY),
                                BorderColor::all(palette::EDGE),
                            ))
                            .with_children(|button| {
                                button.spawn((
                                    ReplyText(index),
                                    Text::new(""),
                                    text_font(REPLY_FONT_PX),
                                    TextColor(palette::TEXT),
                                    Pickable::IGNORE,
                                ));
                            });
                    }
                });
        });
}

/// The conversation on the screen. The delivery box has its own screen in the engine.
fn open_dialog(snap: &SceneSnapshot) -> Option<&DialogState> {
    snap.dialog.as_ref().filter(|_| snap.delivery_box.is_none())
}

/// The command that gives the server one reply, or the next line when the line has no replies.
fn reply_command(dialog: &DialogState, choice: u32) -> AgentCommand {
    if dialog.custom_menu {
        return AgentCommand::CustomMenuRespond {
            title: dialog.prompt.clone().unwrap_or_default(),
            option: dialog.choices.get(choice as usize).cloned(),
        };
    }
    AgentCommand::EndEventChoice {
        event_id: dialog.npc_id,
        act_index: dialog.act_index,
        event_num: dialog.event_para,
        choice,
    }
}

/// The command that leaves the conversation, or `None` when the game does not let the player leave.
fn leave_command(dialog: &DialogState) -> Option<AgentCommand> {
    if dialog.text_entry {
        return Some(AgentCommand::TextInput {
            text: String::new(),
        });
    }
    if dialog.custom_menu {
        return Some(AgentCommand::CustomMenuRespond {
            title: dialog.prompt.clone().unwrap_or_default(),
            option: None,
        });
    }
    dialog.cancel_armed.then_some(AgentCommand::EndEventBack)
}

fn reply_count(dialog: &DialogState) -> usize {
    dialog.choices.len().min(MAX_REPLIES)
}

/// The keys and the clicks of a conversation. A key that the conversation uses does nothing else.
#[allow(clippy::too_many_arguments)]
pub fn dialogue_input_system(
    mut keys: MessageReader<KeyboardInput>,
    key_state: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    pointer: Res<MousePointer>,
    under: Res<UnderPointer>,
    scene: Res<SceneState>,
    time: Res<Time<Real>>,
    cmd_tx: Option<Res<CommandTx>>,
    boxes: Query<(), With<DialogueBox>>,
    replies: Query<&ReplyButton>,
    mut dialogue: ResMut<Dialogue>,
    mut focus: ResMut<TextFocus>,
) {
    let (Some(dialog), Some(cmd_tx)) = (open_dialog(&scene.snapshot), cmd_tx) else {
        keys.clear();
        if !dialogue.entry.is_empty() {
            dialogue.entry.clear();
        }
        return;
    };
    // The player types in the chat line: the keys are not for the conversation.
    if focus.active {
        keys.clear();
        return;
    }
    let send = |command: AgentCommand| {
        let _ = cmd_tx.0.try_send(command);
    };
    let count = reply_count(dialog);

    if dialog.text_entry {
        // The typed line has each key, so no key goes to the world.
        focus.closed_this_frame = true;
        for key in keys.read().filter(|key| key.state.is_pressed()) {
            match &key.logical_key {
                Key::Enter => send(AgentCommand::TextInput {
                    text: std::mem::take(&mut dialogue.entry),
                }),
                Key::Escape => {
                    dialogue.entry.clear();
                    if let Some(command) = leave_command(dialog) {
                        send(command);
                    }
                }
                Key::Backspace => {
                    dialogue.entry.pop();
                }
                Key::Space => push_char(&mut dialogue.entry, ' '),
                Key::Character(s) => {
                    for c in s.chars().filter(|c| !c.is_control()) {
                        push_char(&mut dialogue.entry, c);
                    }
                }
                _ => {}
            }
        }
        return;
    }
    keys.clear();

    let mut used_key = false;
    if key_state.just_pressed(KeyCode::Escape) {
        used_key = true;
        tracing::debug!(
            cancel_armed = dialog.cancel_armed,
            custom_menu = dialog.custom_menu,
            replies = count,
            "escape in a conversation"
        );
        match leave_command(dialog) {
            Some(command) => send(command),
            None => dialogue.refused_until = time.elapsed_secs_f64() + REFUSED_SECS,
        }
    } else if count == 0 {
        if key_state.just_pressed(KeyCode::Space) || key_state.just_pressed(KeyCode::Enter) {
            used_key = true;
            send(reply_command(dialog, NEXT_LINE_CHOICE));
        }
    } else if let Some(choice) = REPLY_KEYS
        .iter()
        .take(count)
        .position(|key| key_state.just_pressed(*key))
    {
        used_key = true;
        send(reply_command(dialog, choice as u32));
    }
    // While the replies are on the screen, a number key is a reply and not a slot of the bar.
    let number_held = REPLY_KEYS.iter().any(|key| key_state.just_pressed(*key));
    if used_key || (count > 0 && number_held) {
        focus.closed_this_frame = true;
    }

    let clicked = buttons.just_released(MouseButton::Left)
        && !pointer.left_dragged
        && !pointer.left_drag_ended;
    if !clicked {
        return;
    }
    let reply = under
        .0
        .iter()
        .find_map(|entity| replies.get(*entity).ok())
        .map(|button| button.0);
    match reply {
        Some(choice) if choice < count => send(reply_command(dialog, choice as u32)),
        Some(_) => {}
        None if count == 0 && under.0.iter().any(|entity| boxes.contains(*entity)) => {
            send(reply_command(dialog, NEXT_LINE_CHOICE));
        }
        None => {}
    }
}

fn push_char(entry: &mut String, c: char) {
    if entry.chars().count() < ENTRY_MAX_CHARS {
        entry.push(c);
    }
}

fn speaker(snap: &SceneSnapshot, dialog: &DialogState) -> String {
    dialog
        .npc_name
        .clone()
        .or_else(|| {
            snap.entities
                .iter()
                .find(|e| e.id == dialog.npc_id)
                .and_then(|e| e.name.clone())
        })
        .unwrap_or_default()
}

/// The text of the box, and the hint under it.
fn body_and_hint(dialog: &DialogState, entry: &str) -> (String, &'static str) {
    if dialog.text_entry {
        let prompt = dialog.prompt.as_deref().unwrap_or(ENTRY_PROMPT);
        return (format!("{prompt}\n{entry}{CARET}"), ENTRY_HINT);
    }
    let text = dialog.prompt.clone().unwrap_or_default();
    let hint = if !dialog.choices.is_empty() {
        REPLY_HINT
    } else if dialog.auto_advance.is_some() {
        ""
    } else {
        NEXT_HINT
    };
    (text, hint)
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

/// Shows the portrait when the speaker has a model, and makes room for it in the box.
#[allow(clippy::type_complexity)]
pub fn update_portrait_layout(
    portrait: Option<Res<Portrait>>,
    mut frame: Query<
        &mut Node,
        (
            With<DialogueBox>,
            Without<PortraitFrame>,
            Without<ReplyStack>,
        ),
    >,
    mut picture: Query<
        &mut Node,
        (
            With<PortraitFrame>,
            Without<DialogueBox>,
            Without<ReplyStack>,
        ),
    >,
    mut stack: Query<
        &mut Node,
        (
            With<ReplyStack>,
            Without<DialogueBox>,
            Without<PortraitFrame>,
        ),
    >,
) {
    let visible = portrait.is_some_and(|portrait| portrait.visible);
    let room = if visible {
        PORTRAIT_PX + PORTRAIT_RIGHT_PX
    } else {
        0.0
    };
    if let Ok(mut picture) = picture.single_mut() {
        set_display(&mut picture, shown(visible));
    }
    if let Ok(mut frame) = frame.single_mut() {
        let padding = Val::Px(BOX_PAD_X_PX + room);
        if frame.padding.right != padding {
            frame.padding.right = padding;
        }
    }
    if let Ok(mut stack) = stack.single_mut() {
        let right = Val::Px(room);
        if stack.right != right {
            stack.right = right;
        }
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_dialogue(
    scene: Res<SceneState>,
    time: Res<Time<Real>>,
    dialogue: Res<Dialogue>,
    under: Res<UnderPointer>,
    mut frame: Query<
        &mut Node,
        (
            With<DialogueBox>,
            Without<SpeakerPlate>,
            Without<ReplyButton>,
        ),
    >,
    mut plate: Query<
        &mut Node,
        (
            With<SpeakerPlate>,
            Without<DialogueBox>,
            Without<ReplyButton>,
        ),
    >,
    mut name: Query<
        &mut Text,
        (
            With<SpeakerName>,
            Without<DialogueBody>,
            Without<DialogueHint>,
            Without<ReplyText>,
        ),
    >,
    mut body: Query<
        &mut Text,
        (
            With<DialogueBody>,
            Without<SpeakerName>,
            Without<DialogueHint>,
            Without<ReplyText>,
        ),
    >,
    mut hint: Query<
        &mut Text,
        (
            With<DialogueHint>,
            Without<SpeakerName>,
            Without<DialogueBody>,
            Without<ReplyText>,
        ),
    >,
    mut buttons: Query<
        (Entity, &ReplyButton, &mut Node, &mut BackgroundColor),
        (Without<DialogueBox>, Without<SpeakerPlate>),
    >,
    mut labels: Query<
        (&ReplyText, &mut Text),
        (
            Without<SpeakerName>,
            Without<DialogueBody>,
            Without<DialogueHint>,
        ),
    >,
) {
    let Ok(mut frame) = frame.single_mut() else {
        return;
    };
    let snap = &scene.snapshot;
    let Some(dialog) = open_dialog(snap) else {
        set_display(&mut frame, Display::None);
        return;
    };
    set_display(&mut frame, Display::Flex);
    let who = speaker(snap, dialog);
    if let Ok(mut plate) = plate.single_mut() {
        set_display(&mut plate, shown(!who.is_empty()));
    }
    if let Ok(mut text) = name.single_mut() {
        set_text(&mut text, who);
    }
    let (text, hint_text) = body_and_hint(dialog, &dialogue.entry);
    if let Ok(mut body) = body.single_mut() {
        set_text(&mut body, text);
    }
    if let Ok(mut hint) = hint.single_mut() {
        let refused = time.elapsed_secs_f64() < dialogue.refused_until;
        let shown_hint = if refused { LOCKED_HINT } else { hint_text };
        set_text(&mut hint, shown_hint.to_string());
    }
    let count = if dialog.text_entry {
        0
    } else {
        reply_count(dialog)
    };
    for (entity, button, mut node, mut fill) in &mut buttons {
        set_display(&mut node, shown(button.0 < count));
        let wanted = if under.0.contains(&entity) {
            REPLY_HOVER
        } else {
            REPLY
        };
        if fill.0 != wanted {
            fill.0 = wanted;
        }
    }
    for (label, mut text) in &mut labels {
        let value = match dialog.choices.get(label.0).filter(|_| label.0 < count) {
            // The first nine replies have a number key.
            Some(choice) if label.0 < REPLY_KEYS.len() => format!("{}   {choice}", label.0 + 1),
            Some(choice) => choice.clone(),
            None => String::new(),
        };
        set_text(&mut text, value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn speech(prompt: &str) -> DialogState {
        DialogState {
            npc_id: 7,
            act_index: 3,
            event_para: 42,
            prompt: Some(prompt.to_string()),
            cancel_armed: true,
            ..default()
        }
    }

    #[test]
    fn a_line_with_no_replies_goes_to_the_next_line_with_choice_zero() {
        let command = reply_command(&speech("Hello."), NEXT_LINE_CHOICE);
        assert!(matches!(
            command,
            AgentCommand::EndEventChoice {
                event_id: 7,
                act_index: 3,
                event_num: 42,
                choice: 0
            }
        ));
    }

    #[test]
    fn a_custom_menu_replies_with_the_text_of_the_reply() {
        let mut dialog = speech("Which?");
        dialog.custom_menu = true;
        dialog.choices = vec!["First".into(), "Second".into()];
        match reply_command(&dialog, 1) {
            AgentCommand::CustomMenuRespond { title, option } => {
                assert_eq!(title, "Which?");
                assert_eq!(option.as_deref(), Some("Second"));
            }
            other => panic!("unexpected command: {other:?}"),
        }
    }

    #[test]
    fn the_player_can_not_leave_a_conversation_that_the_game_locks() {
        let mut dialog = speech("Stay.");
        assert!(matches!(
            leave_command(&dialog),
            Some(AgentCommand::EndEventBack)
        ));
        dialog.cancel_armed = false;
        assert!(leave_command(&dialog).is_none());
    }

    #[test]
    fn the_hint_follows_the_kind_of_line() {
        let mut dialog = speech("Hello.");
        assert_eq!(body_and_hint(&dialog, "").1, NEXT_HINT);
        dialog.choices = vec!["Yes".into()];
        assert_eq!(body_and_hint(&dialog, "").1, REPLY_HINT);
        dialog.text_entry = true;
        let (body, hint) = body_and_hint(&dialog, "Bob");
        assert_eq!(hint, ENTRY_HINT);
        assert!(body.ends_with("Bob_"));
    }
}
