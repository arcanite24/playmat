//! Essence Filter: "Destroy all enchantments or all nonwhite enchantments."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("EssenceFilter.EssenceFilterEffect", apply)];

/// Asks whether to destroy all enchantments (otherwise all nonwhite enchantments), then destroys them.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let destroy_all = choose_use(
        game,
        d,
        you,
        "Destroy all enchantments? (otherwise all nonwhite enchantments are destroyed)",
    )?;
    let targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|p| {
            game.has_type(*p, CardType::Enchantment) && (destroy_all || !game.colors(*p).contains(&Color::W))
        })
        .collect();
    for p in targets {
        if game.obj(p).zone == Zone::Battlefield {
            destroy(game, p);
        }
    }
    Some(())
}
