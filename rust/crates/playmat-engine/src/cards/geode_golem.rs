//! Geode Golem: "Whenever Geode Golem deals combat damage to a player, you may cast your commander from the command
//! zone without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GeodeGolem.GeodeGolemEffect", apply)];

/// Offers to cast one of the controller's commanders in the command zone without paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let commanders: Vec<ObjId> = game
        .command
        .iter()
        .copied()
        .filter(|&c| game.obj(c).is_commander && game.obj(c).owner == you)
        .collect();
    if commanders.is_empty() {
        return Some(());
    }
    let filter = crate::card::Filter::default();
    if !cast_one_for_free_from(game, d, you, cx.source_id(), &filter, &commanders) {
        return None;
    }
    Some(())
}
