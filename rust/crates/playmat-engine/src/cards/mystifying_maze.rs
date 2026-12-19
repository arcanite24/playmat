//! Mystifying Maze: "{4}, {T}: Exile target attacking creature an opponent controls. At the beginning of the next
//! end step, return it to the battlefield tapped under its owner's control."

use super::*;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[Handler::effect("MystifyingMaze.MystifyingMazeEffect", apply)];

/// Exiles the targeted attacking creature; if it is not a token and remains in exile, schedules returning it to the
/// battlefield tapped under its owner's control at the beginning of the next end step.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let is_token = game.obj(perm).token;
    game.move_to(perm, Zone::Exile);
    if !is_token && game.obj(perm).zone == Zone::Exile {
        let zcc = game.obj(perm).zcc;
        let delayed = Delayed {
            rule: "At the beginning of the next end step, return it to the battlefield tapped under its owner's control."
                .into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: Vec::new(),
            source_zcc: cx.source.1,
            fixed: Vec::new(),
            return_tapped: vec![(perm, zcc)],
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step.push(StackItem {
            delayed: Some(Arc::new(delayed)),
            ..StackItem::spell(cx.source_id(), cx.controller())
        });
    }
    Some(())
}
