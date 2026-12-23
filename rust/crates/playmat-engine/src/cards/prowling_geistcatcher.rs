//! Prowling Geistcatcher: "Whenever you sacrifice another creature, exile it. If that creature was a token, put a
//! +1/+1 counter on Prowling Geistcatcher."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ProwlingGeistcatcher.ProwlingGeistcatcherExileEffect", apply)];

/// Exiles the sacrificed creature linked to this source, and if it was a token puts a +1/+1 counter on this source.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(sacrificed) = cx.obj(0) else { return Some(()) };
    let was_token = game.obj(sacrificed).token;
    if game.obj(sacrificed).zone == Zone::Graveyard || game.obj(sacrificed).zone == Zone::Battlefield {
        game.move_to(sacrificed, Zone::Exile);
        if game.obj(sacrificed).zone == Zone::Exile {
            game.obj_mut(sacrificed).exiled_with = Some(cx.source);
        }
    }
    if was_token && cx.source_on_battlefield(game) {
        let src = cx.source_id();
        let n = counters_to_add(game, src, "+1/+1", 1, Some(cx.controller()), false);
        if n > 0 {
            game.obj_mut(src).add_counters("+1/+1", n);
            note(game, EventKind::Counters, Some(cx.controller()), None, Some(Target::Obj(src)), n);
            counters_put_triggers(game, src, "+1/+1", n, Some(cx.controller()));
        }
    }
    Some(())
}
