//! Primordial Mist: "At the beginning of your end step, you may manifest the top card of your library. Exile a
//! face-down permanent you control face up: You may play that card this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::pay_cost("PrimordialMist.PrimordialMistCost", can_pay_fn, pay_fn),
    Handler::effect("PrimordialMist.PrimordialMistCastFromExileEffect", noop),
];

fn face_down_controlled(game: &Game, seat: Seat) -> Vec<ObjId> {
    game.battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.controller == seat && o.face_down && !o.phased_out
        })
        .collect()
}

fn can_pay_fn(game: &Game, cx: &PayCostCx) -> bool {
    !face_down_controlled(game, cx.seat).is_empty()
}

fn pay_fn(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let eligible = face_down_controlled(game, cx.seat);
    if eligible.is_empty() {
        return Some(false);
    }
    let chosen = choose_cards(
        game,
        d,
        cx.seat,
        &eligible,
        &eligible,
        1,
        1,
        "face-down permanent to exile face up",
    )?;
    let Some(&perm) = chosen.first() else {
        return Some(false);
    };
    let turn = game.turn;
    game.move_to(perm, Zone::Exile);
    if game.obj(perm).zone == Zone::Exile {
        let o = game.obj_mut(perm);
        o.exiled_face_down = false;
        o.may_play = Some((cx.seat, turn));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.may_play_if = None;
        o.any_mana = false;
        o.cast_only = false;
    }
    Some(true)
}

fn noop(_game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    Some(())
}
