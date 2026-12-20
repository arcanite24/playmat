//! Doomgape: "Trample. At the beginning of your upkeep, sacrifice a creature. You gain life equal to that creature's
//! toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Doomgape.DoomgapeEffect", apply)];

/// Sacrifices a creature controlled by the controller and gains life equal to its toughness as it left the
/// battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures = controlled_creatures(game, you);
    if creatures.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &creatures, &creatures, 1, 1, "creature to sacrifice")?;
    let Some(creature) = chosen.first().copied() else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let toughness = game.power_toughness(creature).1;
    sacrifice(game, creature);
    if game.obj(creature).zone != Zone::Battlefield {
        let lki_toughness = game.obj(creature).toughness_lki.unwrap_or(toughness);
        gain_life(game, you, lki_toughness);
    }
    Some(())
}
