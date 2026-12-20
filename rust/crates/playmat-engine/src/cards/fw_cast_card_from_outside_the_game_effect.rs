//! `CastCardFromOutsideTheGameEffect(filter, ruleText)`: repeatedly offers to cast a card matching `filter` from
//! outside the game (the sideboard) without paying its mana cost (Spawnsire of Ulamog).

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("CastCardFromOutsideTheGameEffect", apply).args(&["filter", "text"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(filter) = cx.filters.first() else { return Some(()) };
    while choose_use(game, d, you, "Cast a card from outside the game?")? {
        let outside = game.player(you).outside.clone();
        if outside.is_empty() {
            if log::kept(game) {
                log::inform(game, "You have no cards outside the game.".into());
            }
            return Some(());
        }
        let possible: Vec<ObjId> = outside
            .iter()
            .copied()
            .filter(|&c| game.filter_matches(filter, you, Some(cx.source_id()), c))
            .collect();
        if possible.is_empty() {
            if log::kept(game) {
                log::inform(game, "You have no matching cards outside the game.".into());
            }
            return Some(());
        }
        let chosen = choose_cards(game, d, you, &possible, &possible, 1, 1, "Cast a card from outside the game")?;
        if let Some(&card) = chosen.first() {
            cast_free(game, d, you, card);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
