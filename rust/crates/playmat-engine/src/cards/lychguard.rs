//! Lychguard: "Guardian Protocols - {3}{B}, Sacrifice Lychguard: Return all legendary creature cards from your
//! graveyard to your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Lychguard.LychguardEffect", apply)];

/// Returns all legendary cards from your graveyard to your hand.
/// Matches XMage Java's exact filter (`SuperType.LEGENDARY` without `CardType.CREATURE`).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.has_supertype(c, "LEGENDARY"))
        .collect();
    for c in cards {
        game.move_to(c, Zone::Hand);
    }
    Some(())
}
