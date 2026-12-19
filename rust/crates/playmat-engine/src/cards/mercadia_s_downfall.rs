//! Mercadia's Downfall: "Each attacking creature gets +1/+0 until end of turn for each nonbasic land defending
//! player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MercadiasDownfall.MercadiasDownfallEffect", apply)];

/// Gives each attacking creature +1/+0 until end of turn for each nonbasic land its defending player controls.
fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let battlefield: Vec<ObjId> = game.battlefield.iter().copied().collect();
    for &p in &battlefield {
        let o = game.obj(p);
        if o.zone != Zone::Battlefield || !game.has_type(p, CardType::Creature) {
            continue;
        }
        let Some(defender) = o.attacking else { continue };
        let nonbasic_lands = battlefield
            .iter()
            .filter(|&&l| {
                game.obj(l).zone == Zone::Battlefield
                    && game.obj(l).controller == defender
                    && game.has_type(l, CardType::Land)
                    && !game.has_supertype(l, "BASIC")
            })
            .count() as i32;
        boost(game, p, nonbasic_lands, 0, Duration::EndOfTurn);
    }
    Some(())
}
