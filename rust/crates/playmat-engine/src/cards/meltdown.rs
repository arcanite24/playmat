//! Meltdown: "Destroy each artifact with mana value X or less."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Meltdown.MeltdownEffect", apply)];

/// Destroys every artifact on the battlefield with mana value less than or equal to X (allowing regeneration).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x = cx.item.x;
    for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if game.obj(p).zone == Zone::Battlefield
            && game.has_type(p, CardType::Artifact)
            && (game.obj(p).def.mana_value() as i32) <= x
        {
            destroy(game, p);
        }
    }
    Some(())
}
