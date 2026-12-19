//! Suspend Aggression: "Exile target nonland permanent and the top card of your library. For each of those cards,
//! its owner may play it until the end of their next turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SuspendAggression.SuspendAggressionEffect", apply)];

/// Exiles the targeted nonland permanent (if still on the battlefield) and the top card of your library (if any),
/// letting each exiled non-token card's owner play it until the end of their next turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut to_exile: Vec<ObjId> = Vec::new();
    if let Some(perm) = cx.obj(0) {
        if game.obj(perm).zone == Zone::Battlefield {
            to_exile.push(perm);
        }
    }
    if let Some(&top) = game.player(you).library.first() {
        if !to_exile.contains(&top) {
            to_exile.push(top);
        }
    }
    if to_exile.is_empty() {
        return Some(());
    }
    for &c in &to_exile {
        game.move_to(c, Zone::Exile);
    }
    let seats = game.seats();
    let active = game.active;
    for c in to_exile {
        if game.obj(c).zone != Zone::Exile || game.obj(c).token {
            continue;
        }
        let owner = game.obj(c).owner;
        let offset = match active {
            Some(act) if act != owner && seats > 0 => (owner + seats - act) % seats,
            _ => seats,
        };
        let until = game.turn + offset as u32;
        let o = game.obj_mut(c);
        o.may_play = Some((owner, until));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.may_play_if = None;
        o.cast_only = false;
    }
    Some(())
}
