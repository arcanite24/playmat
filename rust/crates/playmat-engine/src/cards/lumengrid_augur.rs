//! Lumengrid Augur: "{1}, {T}: Target player draws a card, then discards a card. If that player discards an artifact
//! card this way, untap Lumengrid Augur."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LumengridAugur.LumengridAugurEffect", apply)];

/// Target player draws a card and discards a card; if the discarded card is an artifact, untaps Lumengrid Augur.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    draw(game, player, 1);
    let discarded = discard(game, d, player, 1);
    if d.stopped() {
        return None;
    }
    if discarded.first().is_some_and(|&c| game.obj(c).def.is(CardType::Artifact)) && cx.source_on_battlefield(game) {
        untap_permanent(game, cx.source_id());
    }
    Some(())
}
