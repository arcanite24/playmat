//! Mount Doom: "{T}, Pay 1 life: Add {B} or {R}. {1}{B}{R}, {T}: Mount Doom deals 1 damage to each opponent.
//! {5}{B}{R}, {T}, Sacrifice Mount Doom and a legendary artifact: Choose up to two creatures, then destroy the rest.
//! Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MountDoom.MountDoomEffect", apply)];

/// Lets the controller choose up to two creatures (not targeted), then destroys every other creature on the
/// battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|&o| game.has_type(o, CardType::Creature)).collect();
    let chosen = choose_cards(game, d, you, &creatures, &creatures, 0, 2, &item_rule(game, cx.item))?;
    for c in creatures {
        if !chosen.contains(&c) && game.obj(c).zone == Zone::Battlefield {
            destroy(game, c);
        }
    }
    Some(())
}
