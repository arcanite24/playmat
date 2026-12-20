//! Linessa, Zephyr Mage: "Grandeur: Discard another card named Linessa, Zephyr Mage: Target player returns a creature
//! they control to its owner's hand, then repeats this process for an artifact, an enchantment, and a land."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LinessaZephyrMage.LinessaZephyrMageEffect", apply)];

/// Target player sequentially returns a creature, an artifact, an enchantment, and a land they control to its owner's
/// hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    for card_type in [CardType::Creature, CardType::Artifact, CardType::Enchantment, CardType::Land] {
        let candidates: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|o| game.obj(*o).controller == target_player && game.has_type(*o, card_type))
            .collect();
        if candidates.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, target_player, &candidates, &candidates, 1, 1, "")?;
        if let Some(&perm) = chosen.first() {
            if game.obj(perm).zone == Zone::Battlefield {
                game.move_to(perm, Zone::Hand);
            }
        }
    }
    Some(())
}
