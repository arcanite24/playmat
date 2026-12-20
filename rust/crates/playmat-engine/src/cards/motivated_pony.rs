//! Motivated Pony: "Trample. Haste. Whenever Motivated Pony attacks, attacking creatures get +1/+1 until end of turn.
//! If a Food entered the battlefield under your control this turn, untap those creatures and they get an additional
//! +2/+2 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MotivatedPony.MotivatedPonyEffect", apply)];

/// Gives attacking creatures +1/+1 until end of turn, or +3/+3 and untaps them if a Food entered under the
/// controller's control this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let food_entered = game.watch.entered_permanents.iter().any(|&(id, zcc, seat)| {
        if seat != you {
            return false;
        }
        let o = game.obj(id);
        if o.zone == Zone::Battlefield && o.zcc == zcc {
            game.has_subtype(id, "Food")
        } else {
            o.lki_def.as_ref().unwrap_or(&o.def).subtypes.iter().any(|s| s == "Food")
        }
    });
    let amount = if food_entered { 3 } else { 1 };
    let attackers: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).attacking.is_some() && game.has_type(o, CardType::Creature))
        .collect();
    for &c in &attackers {
        boost(game, c, amount, amount, Duration::EndOfTurn);
    }
    if food_entered {
        for &c in &attackers {
            if game.obj(c).zone == Zone::Battlefield {
                untap_permanent(game, c);
            }
        }
    }
    Some(())
}
