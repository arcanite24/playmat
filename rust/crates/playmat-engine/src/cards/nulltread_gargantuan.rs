//! Nulltread Gargantuan: "When Nulltread Gargantuan enters, put a creature you control on top of its owner's
//! library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NulltreadGargantuan.NulltreadGargantuanEffect", apply)];

/// Chooses a creature the controller controls (not targeted) and puts it on top of its owner's library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == you && game.has_type(id, CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let Some(&picked) = choose_cards(game, d, you, &creatures, &creatures, 1, 1, "")?.first() else {
        return Some(());
    };
    if game.obj(picked).zone == Zone::Battlefield {
        to_library(game, picked, true);
    }
    Some(())
}
