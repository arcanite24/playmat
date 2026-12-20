//! Aurelia's Fury: "Aurelia's Fury deals X damage divided as you choose among any number of targets. Tap each
//! creature dealt damage this way. Players dealt damage this way can't cast noncreature spells this turn."

use super::*;
use crate::card::CardDef;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("AureliasFury.AureliasFuryEffect", apply),
    Handler::rule("AureliasFury.AureliasFuryCantCastEffect", Rule::CantCast(cant_cast_noncreature)),
];

/// Tap each creature dealt damage by this spell and prevent each player dealt damage by this spell from casting
/// noncreature spells this turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, src_zcc) = cx.source;
    let mut creatures: Vec<(ObjId, u32)> = Vec::new();
    let mut players: Vec<Seat> = Vec::new();
    for seen in &game.watch.damage {
        if seen.source == src && seen.source_zcc == src_zcc && seen.amount > 0 {
            match seen.to {
                Target::Obj(o) => {
                    let pair = (o, seen.to_zcc);
                    if !creatures.contains(&pair) {
                        creatures.push(pair);
                    }
                }
                Target::Player(p) => {
                    if !players.contains(&p) {
                        players.push(p);
                    }
                }
            }
        }
    }
    for (o, zcc) in creatures {
        if game.obj(o).zone == Zone::Battlefield
            && game.obj(o).zcc == zcc
            && game.has_type(o, CardType::Creature)
        {
            tap(game, o);
        }
    }
    if !players.is_empty() {
        let handler =
            serde_json::from_value(serde_json::json!("AureliasFury.AureliasFuryCantCastEffect")).ok()?;
        for p in players {
            let e = EffectDef::CardStatic {
                handler,
                args: Vec::new(),
                effects: Vec::new(),
                filters: Vec::new(),
                abilities: Vec::new(),
            };
            cx.run_on(game, d, &[e], vec![Target::Player(p)]);
        }
    }
    Some(())
}

/// The player dealt damage can't cast noncreature spells this turn
fn cant_cast_noncreature(_: &Game, cx: &StaticCx, seat: Seat, _: ObjId, face: &CardDef) -> bool {
    cx.target_player(0) == Some(seat) && !face.is(CardType::Creature)
}
