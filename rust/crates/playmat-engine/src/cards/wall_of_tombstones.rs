//! Wall of Tombstones: "At the beginning of your upkeep, change Wall of Tombstones's base toughness to 1 plus the
//! number of creature cards in your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WallOfTombstones.WallOfTombstonesEffect", apply)];

/// Adds a custom-duration layer 7b effect setting Wall of Tombstones's base toughness to 1 plus the number of creature
/// cards currently in its controller's graveyard.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let count = game
        .player(you)
        .graveyard
        .iter()
        .filter(|&&c| game.has_type(c, CardType::Creature))
        .count() as i32;
    let new_toughness = 1i32.saturating_add(count);
    let (src, zcc) = cx.source;
    let at = game.timestamp();
    game.base_pt_sets.push(crate::state::BasePtSet {
        id: src,
        zcc,
        power: None,
        toughness: Some(crate::card::Amount::Fixed(new_toughness)),
        source: src,
        controller: you,
        x: cx.item.x,
        at,
        until_eot: false,
    });
    Some(())
}
