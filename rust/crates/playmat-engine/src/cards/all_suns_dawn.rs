//! All Suns' Dawn: "For each color, return up to one target card of that color from your graveyard to your hand.
//! Exile All Suns' Dawn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AllSunsDawn.AllSunsDawnEffect", apply)];

/// Moves each still-legal targeted graveyard card (one per color target group, deduplicated) to its owner's hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut cards = Vec::new();
    for group in cx.legal {
        if let Some(Target::Obj(o)) = group.iter().find(|t| matches!(t, Target::Obj(_))) {
            if game.obj(*o).zone == Zone::Graveyard && !cards.contains(o) {
                cards.push(*o);
            }
        }
    }
    for c in cards {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Hand);
        }
    }
    Some(())
}
