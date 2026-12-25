//! Firestorm Phoenix: "Flying. If Firestorm Phoenix would die, return Firestorm Phoenix to its owner's hand instead.
//! Until that player's next turn, that player plays with that card revealed in their hand and can't play it."

use super::*;
use crate::state::ResolvedStatic;

const CANT_CAST: &str = "FirestormPhoenix.FirestormPhoenixRestrictEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::replacement(
        "FirestormPhoenix.FirestormPhoenixEffect",
        &[EventType::ZoneChange],
        applies_die,
        replace_die,
    )
    .in_any_zone(),
    Handler::rule(CANT_CAST, Rule::CantCast(cant_cast_this)).until_your_next_turn(),
];

fn applies_die(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.target == Some(cx.source) && ev.from == Some(Zone::Battlefield) && ev.to == Some(Zone::Graveyard)
}

fn replace_die(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let src = cx.source;
    let owner = game.obj(src).owner;
    ev.to = ev.from;
    game.move_to(src, Zone::Hand);
    if game.obj(src).zone == Zone::Hand {
        let zcc = game.obj(src).zcc;
        if let Ok(handler) = serde_json::from_value::<StaticHandler>(serde_json::json!(CANT_CAST)) {
            let effect = EffectDef::CardStatic {
                handler,
                args: Vec::new(),
                effects: Vec::new(),
                filters: Vec::new(),
                abilities: Vec::new(),
            };
            let timestamp = game.timestamp();
            game.card_statics.push(ResolvedStatic {
                effect,
                source: src,
                controller: owner,
                timestamp,
                targets: vec![(Target::Obj(src), zcc)],
                until_turn_of: Some(owner),
                lasting: false,
            });
        }
    }
    true
}

fn cant_cast_this(game: &Game, cx: &StaticCx, _seat: Seat, id: ObjId, _face: &CardDef) -> bool {
    cx.target_obj(game, 0) == Some(id)
}
