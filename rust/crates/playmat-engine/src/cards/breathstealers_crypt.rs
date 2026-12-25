//! Breathstealer's Crypt: "If a player would draw a card, instead they draw a card and reveal it. If it's a creature
//! card, that player discards it unless they pay 3 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "BreathstealersCrypt.BreathstealersCryptEffect",
    &[EventType::DrawCard],
    applies,
    replace_d,
)];

fn applies(_game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DrawCard
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let seat = ev.player;
    let Some(top) = game.player(seat).library.first().copied() else {
        return Some(true);
    };
    let before = game.player(seat).drawn;
    draw_one_d(game, Some(d), seat, &ev.applied);
    if d.stopped() {
        return None;
    }
    if game.player(seat).drawn == before {
        return Some(true);
    }
    if log::kept(game) {
        let line = format!("{} reveals {}", log::player(seat), log::object(game, top));
        log::inform(game, line);
    }
    if !game.obj(top).def.types.contains(&CardType::Creature) {
        return Some(true);
    }
    if game.obj(top).zone != Zone::Hand {
        return Some(true);
    }
    let cost = CostDef::PayLifeCost { amount: 3 };
    let paid = if can_pay_cost(game, seat, cx.source, &cost) {
        let msg = format!("Pay 3 life or discard {}?", game.obj(top).def.name);
        let pay = ask_choice_bool(game, d, seat, msg, "Pay 3 life", "Discard")?;
        pay && pay_cost(game, d, seat, cx.source, &cost)
    } else {
        false
    };
    if !paid && game.obj(top).zone == Zone::Hand {
        discard_card(game, seat, top);
        game.discarded_cards();
    }
    Some(true)
}
