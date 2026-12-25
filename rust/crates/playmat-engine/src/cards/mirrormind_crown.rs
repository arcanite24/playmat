//! Mirrormind Crown: "As long as this Equipment is attached to a creature, the first time you would create one or
//! more tokens each turn, you may instead create that many tokens that are copies of equipped creature. Equip {2}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "MirrormindCrown.MirrormindCrownEffect",
    &[EventType::CreateToken],
    applies,
    replace_d,
)];

fn created_token_this_turn(game: &Game, seat: Seat) -> bool {
    game.battlefield
        .iter()
        .any(|&id| {
            let o = game.obj(id);
            o.token && o.controller == seat && o.entered_turn == game.turn
        })
        || game
            .watch
            .left_battlefield
            .iter()
            .any(|l| l.token && l.controller == seat && game.obj(l.id).entered_turn == game.turn)
}

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.kind != EventType::CreateToken || ev.player != cx.controller || ev.amount <= 0 {
        return false;
    }
    if created_token_this_turn(game, cx.controller) {
        return false;
    }
    game.attached(cx.source)
        .is_some_and(|eq| game.obj(eq).zone == Zone::Battlefield && game.has_type(eq, CardType::Creature))
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let you = cx.controller;
    let Some(equipped) = game.attached(cx.source) else {
        return Some(false);
    };
    if game.obj(equipped).zone != Zone::Battlefield || !game.has_type(equipped, CardType::Creature) {
        return Some(false);
    }
    if !choose_use(game, d, you, "Have the tokens be copies of the equipped creature?")? {
        return Some(false);
    }
    let copy_def = game
        .obj(equipped)
        .copied_def
        .clone()
        .unwrap_or_else(|| game.obj(equipped).def.clone());
    let amount = ev.amount.max(0);
    for _ in 0..amount {
        let id = game.create_obj(copy_def.clone(), you, Zone::Library);
        let o = game.obj_mut(id);
        o.token = true;
        o.trigger_order = (1 << 32) + id.0 as u64;
        enter_battlefield(game, d, id, you, false);
        if d.stopped() {
            return None;
        }
    }
    Some(true)
}
