//! Fractured Identity: "Exile target nonland permanent. Each player other than its controller creates a
//! token that's a copy of it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FracturedIdentity.FracturedIdentityEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let orig_controller = game.obj(perm).controller;
    let copiable_def = game.obj(perm).copiable();
    game.move_to(perm, Zone::Exile);
    let you = cx.controller();
    let n = game.seats();
    for offset in 0..n {
        let seat = (you + offset) % n;
        if game.player(seat).lost || seat == orig_controller {
            continue;
        }
        let mut count = token_copies(game, seat, &copiable_def) as i32;
        let mut token_controller = seat;
        if count > 0 && cards::any_replacement(game, cards::EventType::CreateToken) {
            let mut ev = cards::Event {
                amount: count,
                target: Some(cx.source_id()),
                combat: copiable_def.is(CardType::Creature),
                ..cards::Event::new(cards::EventType::CreateToken, seat)
            };
            if cards::replace_event(game, &mut ev, 0) {
                count = 0;
            } else {
                count = ev.amount.max(0);
                token_controller = ev.player;
            }
        }
        for _ in 0..count {
            let token_def = made_token(game, token_controller, copiable_def.clone());
            let id = game.create_obj(token_def, token_controller, Zone::Library);
            let o = game.obj_mut(id);
            o.token = true;
            o.trigger_order = (1 << 32) + id.0 as u64;
            enter_battlefield(game, d, id, token_controller, false);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
