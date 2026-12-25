//! Oath of Ghouls: "At the beginning of each player's upkeep, that player chooses target player whose graveyard has
//! fewer creature cards in it than their graveyard does and is their opponent. The first player may return a creature
//! card from their graveyard to their hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("OathOfGhouls.OathOfGhoulsEffect", apply)];

/// If the active player has a creature card in their graveyard, they may choose to return one to their hand.
fn apply(game: &mut Game, d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let Some(active) = game.active else {
        return Some(());
    };
    let creatures: Vec<ObjId> =
        game.player(active).graveyard.iter().copied().filter(|&c| game.has_type(c, CardType::Creature)).collect();
    if creatures.is_empty() {
        return Some(());
    }
    if !choose_use(game, d, active, "Return a creature card from your graveyard to your hand?")? {
        return Some(());
    }
    // `OathOfGhouls.java` calls `firstPlayer.chooseTarget(...)` directly, bypassing `TargetImpl.tryToAutoChoose`.
    let prev = game.player(active).auto_target_off;
    game.player_mut(active).auto_target_off = true;
    let picked = choose_cards(game, d, active, &creatures, &creatures, 1, 1, "");
    game.player_mut(active).auto_target_off = prev;
    let Some(&card) = picked?.first() else {
        return Some(());
    };
    if game.obj(card).zone == Zone::Graveyard {
        game.move_to(card, Zone::Hand);
    }
    Some(())
}
