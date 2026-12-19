//! Phyrexian Rebirth: "Destroy all creatures, then create an X/X colorless Phyrexian Horror artifact creature token,
//! where X is the number of creatures destroyed this way."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("PhyrexianRebirth.PhyrexianRebirthEffect", apply).tokens(&["PhyrexianRebirthHorrorToken"])];

/// Destroys every creature on the battlefield and creates an X/X Horror token for the number destroyed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| !game.obj(p).phased_out && game.has_type(p, CardType::Creature))
        .collect();
    let mut count = 0i32;
    for p in creatures {
        if game.obj(p).zone == Zone::Battlefield {
            let zcc = game.obj(p).zcc;
            destroy(game, p);
            if game.obj(p).zone != Zone::Battlefield || game.obj(p).zcc != zcc {
                count += 1;
            }
        }
    }
    let Some(base) = cx.tokens.first() else { return Some(()) };
    let mut token = base.clone();
    token.power = count;
    token.toughness = count;
    cx.create_tokens(game, d, &token, 1);
    if d.stopped() {
        return None;
    }
    Some(())
}
