//! Eldrazi Monument: "At the beginning of your upkeep, sacrifice a creature. If you can't, sacrifice Eldrazi
//! Monument."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EldraziMonument.EldraziMonumentEffect", apply)];

/// Sacrifices a creature you control; if you can't, sacrifices Eldrazi Monument.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let possible = controlled_creatures(game, you);
    if !possible.is_empty() {
        let chosen = choose_cards(game, d, you, &possible, &possible, 1, 1, "sacrifice a creature")?;
        if let Some(&perm) = chosen.first() {
            if game.obj(perm).zone == Zone::Battlefield {
                sacrifice(game, perm);
                return Some(());
            }
        }
    }
    if cx.source_on_battlefield(game) {
        sacrifice(game, cx.source_id());
    }
    Some(())
}
