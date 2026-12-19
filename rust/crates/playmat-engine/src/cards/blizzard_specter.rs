//! Blizzard Specter: "Whenever Blizzard Specter deals combat damage to a player, choose one: That player returns a
//! permanent they control to its owner's hand; or that player discards a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BlizzardSpecter.ReturnToHandEffect", apply)];

/// The target player chooses a permanent they control and returns it to its owner's hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let perms: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|&p| game.obj(p).controller == target_player).collect();
    if perms.is_empty() {
        return Some(());
    }
    if let Some(&chosen) =
        choose_cards(game, d, target_player, &perms, &perms, 1, 1, "return to its owner's hand")?.first()
    {
        game.move_to(chosen, Zone::Hand);
    }
    Some(())
}
