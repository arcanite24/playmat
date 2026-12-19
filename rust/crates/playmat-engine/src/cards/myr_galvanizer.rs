//! Myr Galvanizer: "Other Myr creatures you control get +1/+1. {1}, {T}: Untap each other Myr you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MyrGalvanizer.MyrGalvanizerEffect", apply)];

/// Untaps every other Myr permanent controlled by the ability's controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let myr: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            o != src
                && game.obj(o).controller == you
                && game.has_type(o, CardType::Creature)
                && game.has_subtype(o, "Myr")
        })
        .collect();
    for p in myr {
        if game.obj(p).zone == Zone::Battlefield {
            untap_permanent(game, p);
        }
    }
    Some(())
}
