//! Szadek, Lord of Secrets: "If Szadek, Lord of Secrets would deal combat damage to a player, instead put that
//! many +1/+1 counters on Szadek and that player mills that many cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "SzadekLordOfSecrets.SzadekLordOfSecretsEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.combat && ev.source == Some(cx.source)
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let amount = ev.amount.max(0);
    if game.obj(cx.source).zone == Zone::Battlefield && amount > 0 {
        put_counters(game, cx.source, "+1/+1", amount, cx.controller);
        let damaged = ev.player;
        let to_mill: Vec<ObjId> = game.player(damaged).library.iter().take(amount as usize).copied().collect();
        for c in to_mill {
            game.move_to(c, Zone::Graveyard);
        }
    }
    true
}
