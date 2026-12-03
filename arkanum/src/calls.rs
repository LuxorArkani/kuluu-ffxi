//! The bar that shows a companion that comes or goes. The server tells when a call starts and
//! when it ends. The bar fills in between, and a companion that goes fades out.

use bevy::prelude::*;
use kuluu_render::components::WorldEntity;
use kuluu_render::ffxi_actor_render::{FfxiRenderActor, FfxiRenderRoot};
use kuluu_render::skinned_ffxi_material::FfxiSkinRegistry;
use kuluu_render::SceneState;
use kuluu_snapshot::{CompanionBook, CompanionCall, CompanionCallEnd};

use crate::targeting::Notice;

const PERCENT_FULL: f32 = 100.0;
const SECS_PER_MS: f32 = 0.001;

/// The part of the model of a companion that the client draws.
const VISIBLE: f32 = 1.0;
const GONE: f32 = 0.0;
/// The time that a companion needs to come back when the player stops its exit.
const RETURN_SECS: f32 = 0.4;

const STATE_STOPPED: u8 = 2;
const STATE_NOT_NOW: u8 = 3;

const UNKNOWN_NAME: &str = "your companion";

#[derive(Component)]
pub struct CallBar;
#[derive(Component)]
pub struct CallFill;
#[derive(Component)]
pub struct CallLabel;

/// The model of a companion that goes away bit by bit, or comes back.
#[derive(Component)]
pub struct Vanish {
    from: f32,
    to: f32,
    elapsed: f32,
    secs: f32,
}

impl Vanish {
    fn shown(&self) -> f32 {
        let done = (self.elapsed / self.secs).clamp(0.0, 1.0);
        self.from + (self.to - self.from) * done
    }
}

pub fn vanish_system(
    time: Res<Time>,
    mut commands: Commands,
    mut going: Query<(Entity, &mut Vanish, &FfxiRenderRoot)>,
    actors: Query<&FfxiRenderActor>,
    mut registry: ResMut<FfxiSkinRegistry>,
) {
    for (entity, mut vanish, root) in &mut going {
        vanish.elapsed += time.delta_secs();
        if let Ok(actor) = actors.get(root.0) {
            for &slot in actor.instance_slots() {
                registry.set_instance_reveal(slot, vanish.shown());
            }
        }
        // A companion that is gone keeps the component: a new model of it does not show.
        if vanish.to == VISIBLE && vanish.elapsed >= vanish.secs {
            commands.entity(entity).remove::<Vanish>();
        }
    }
}

/// The time at which the client saw each call, by the number of the call.
#[derive(Default)]
pub struct CallClock {
    started: Vec<(u32, f64)>,
    ends: u32,
}

fn name_of(book: &CompanionBook, char_id: u32) -> &str {
    book.roster
        .iter()
        .find(|one| one.char_id == char_id)
        .map_or(UNKNOWN_NAME, |one| one.name.as_str())
}

fn set_display(node: &mut Node, display: Display) {
    if node.display != display {
        node.display = display;
    }
}

/// The text of the bar. One call has its own text. Some companions that go at the same time have
/// one text for all of them.
fn label(book: &CompanionBook) -> String {
    let names = |goes: bool| {
        book.calls
            .iter()
            .filter(|call| call.goes == goes)
            .map(|call| name_of(book, call.char_id))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let (comes, goes) = (names(false), names(true));
    if comes.is_empty() {
        format!("Sending {goes} away")
    } else {
        format!("Calling {comes}")
    }
}

/// The call that the bar shows: the one that the player waits for, or the last one that goes.
fn shown(calls: &[CompanionCall]) -> Option<&CompanionCall> {
    calls.iter().find(|call| !call.goes).or(calls.last())
}

fn percent(elapsed_secs: f32, total_ms: u32) -> f32 {
    if total_ms == 0 {
        return PERCENT_FULL;
    }
    PERCENT_FULL * (elapsed_secs / (total_ms as f32 * SECS_PER_MS)).clamp(0.0, 1.0)
}

fn end_text(book: &CompanionBook, end: &CompanionCallEnd) -> Option<String> {
    let name = name_of(book, end.char_id);
    match (end.state, end.goes) {
        (STATE_STOPPED, false) => Some(format!("The call of {name} stopped.")),
        (STATE_STOPPED, true) => Some(format!("{name} stays with you.")),
        (STATE_NOT_NOW, _) => Some(format!("You cannot call {name} now.")),
        _ => None,
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_calls(
    time: Res<Time<Real>>,
    scene: Res<SceneState>,
    mut commands: Commands,
    mut notice: ResMut<Notice>,
    mut clock: Local<CallClock>,
    actors: Query<(Entity, &WorldEntity)>,
    mut bars: Query<&mut Node, (With<CallBar>, Without<CallFill>)>,
    mut fills: Query<&mut Node, With<CallFill>>,
    mut labels: Query<&mut Text, With<CallLabel>>,
) {
    let book = &scene.snapshot.companions;
    let now = time.elapsed_secs_f64();
    let mut vanish = |char_id: u32, from: f32, to: f32, secs: f32| {
        if let Some((entity, _)) = actors.iter().find(|(_, one)| one.id == char_id) {
            commands.entity(entity).insert(Vanish {
                from,
                to,
                elapsed: 0.0,
                secs,
            });
        }
    };

    clock
        .started
        .retain(|(number, _)| book.calls.iter().any(|call| call.number == *number));
    for call in &book.calls {
        if clock
            .started
            .iter()
            .all(|(number, _)| *number != call.number)
        {
            clock.started.push((call.number, now));
            if call.goes {
                let secs = call.total_ms as f32 * SECS_PER_MS;
                vanish(call.char_id, VISIBLE, GONE, secs);
            }
        }
    }
    if clock.ends != book.call_end.count {
        clock.ends = book.call_end.count;
        if let Some(text) = end_text(book, &book.call_end) {
            notice.show(text, now);
        }
        if book.call_end.goes && book.call_end.state == STATE_STOPPED {
            vanish(book.call_end.char_id, GONE, VISIBLE, RETURN_SECS);
        }
    }

    let Ok(mut bar) = bars.single_mut() else {
        return;
    };
    let Some(call) = shown(&book.calls) else {
        set_display(&mut bar, Display::None);
        return;
    };
    set_display(&mut bar, Display::Flex);
    let since = clock
        .started
        .iter()
        .find(|(number, _)| *number == call.number)
        .map_or(0.0, |(_, at)| (now - at) as f32);
    if let Ok(mut fill) = fills.single_mut() {
        let width = Val::Percent(percent(since, call.total_ms));
        if fill.width != width {
            fill.width = width;
        }
    }
    if let Ok(mut text) = labels.single_mut() {
        let wanted = label(book);
        if text.0 != wanted {
            text.0 = wanted;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuluu_snapshot::CompanionEntry;

    fn call(number: u32, char_id: u32, goes: bool) -> CompanionCall {
        CompanionCall {
            number,
            char_id,
            goes,
            total_ms: 2000,
        }
    }

    fn book() -> CompanionBook {
        CompanionBook {
            roster: [(5, "Embers"), (9, "Cinder")]
                .into_iter()
                .map(|(char_id, name)| CompanionEntry {
                    char_id,
                    name: name.to_string(),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn the_bar_names_the_companion_that_comes_before_those_that_go() {
        let mut book = book();
        book.calls = vec![call(1, 5, true), call(2, 9, true)];
        assert_eq!(label(&book), "Sending Embers, Cinder away");
        assert_eq!(shown(&book.calls).map(|one| one.number), Some(2));
        book.calls[0].goes = false;
        assert_eq!(label(&book), "Calling Embers");
        assert_eq!(shown(&book.calls).map(|one| one.number), Some(1));
    }

    #[test]
    fn the_bar_fills_in_the_time_of_the_call() {
        assert_eq!(percent(0.0, 2000), 0.0);
        assert_eq!(percent(1.0, 2000), 50.0);
        assert_eq!(percent(9.0, 2000), PERCENT_FULL);
        assert_eq!(percent(0.0, 0), PERCENT_FULL);
    }

    #[test]
    fn a_companion_that_goes_is_drawn_less_and_less() {
        let mut vanish = Vanish {
            from: VISIBLE,
            to: GONE,
            elapsed: 0.5,
            secs: 2.0,
        };
        assert_eq!(vanish.shown(), 0.75);
        vanish.elapsed = 5.0;
        assert_eq!(vanish.shown(), GONE);
    }

    #[test]
    fn a_call_that_is_done_has_no_text() {
        let book = book();
        let end = |state, goes| CompanionCallEnd {
            count: 1,
            char_id: 5,
            state,
            goes,
        };
        assert_eq!(end_text(&book, &end(1, false)), None);
        assert_eq!(
            end_text(&book, &end(STATE_STOPPED, false)).as_deref(),
            Some("The call of Embers stopped.")
        );
        assert_eq!(
            end_text(&book, &end(STATE_NOT_NOW, false)).as_deref(),
            Some("You cannot call Embers now.")
        );
    }
}
