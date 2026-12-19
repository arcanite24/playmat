//! Catacomb Dragon: "Flying. Whenever Catacomb Dragon becomes blocked by a nonartifact, non-Dragon creature, that
//! creature gets -X/-0 until end of turn, where X is half the creature's power, rounded down."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CatacombDragon.CatacombDragonEffect", apply)];

/// Gives the blocking creature -X/-0 until end of turn, where X is `Math.floorDiv(power, 2)`.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(p).zone != Zone::Battlefield || !game.has_type(p, CardType::Creature) {
        return Some(());
    }
    let unboost = -game.power_toughness(p).0.div_euclid(2);
    let e = EffectDef::BoostTargetEffect {
        power: crate::card::Amount::Fixed(unboost),
        toughness: crate::card::Amount::Fixed(0),
        duration: crate::card::Duration::EndOfTurn,
    };
    cx.run_on(game, d, &[e], vec![Target::Obj(p)]);
    Some(())
}
