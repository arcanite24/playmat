//! Gate to the Aether: "At the beginning of each player's upkeep, that player reveals the top card of their library.
//! If it's an artifact, creature, enchantment, or land card, the player may put it onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GateToTheAether.GateToTheAetherEffect", apply)];

/// The upkeep player reveals the top card of their library and may put it onto the battlefield if it is an artifact,
/// creature, enchantment, or land card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0).or(game.active) else {
        return Some(());
    };
    let Some(card) = game.player(p).library.first().copied() else {
        return Some(());
    };
    let src = cx.source_id();
    let zcc = game.obj(src).zcc;
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc,
        paren: false,
        cards: vec![(card, Zone::Library)],
    });
    let def = &game.obj(card).def;
    let is_match = def.is(CardType::Artifact)
        || def.is(CardType::Creature)
        || def.is(CardType::Enchantment)
        || def.is(CardType::Land);
    if is_match {
        let message = format!("Put {} onto the battlefield?", def.name);
        if choose_use(game, d, p, &message)? {
            enter_battlefield(game, d, card, p, false);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
