//! Knowledge Vault: "{0}: Sacrifice Knowledge Vault. If you do, discard your hand, then put all cards exiled with
//! Knowledge Vault into their owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KnowledgeVault.KnowledgeVaultReturnEffect", apply)];

/// Sacrifices Knowledge Vault; if sacrificed, discards the controller's hand and returns all cards exiled with it to
/// their owners' hands.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let you = cx.controller();
    sacrifice(game, src);
    if !cx.source_on_battlefield(game) {
        for c in game.player(you).hand.clone() {
            discard_card(game, you, c);
        }
        return_from_exile_for_source(game, d, cx.source, "hand");
    }
    Some(())
}
