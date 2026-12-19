//! Orcus, Prince of Undeath: "Flying, trample. When Orcus enters, choose one:
//! - Each other creature gets -X/-X until end of turn. You lose X life.
//! - Return up to X target creature cards with total mana value X or less from your graveyard to the battlefield. They
//!   gain haste until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("OrcusPrinceOfUndeath.OrcusPrinceOfUndeathBoostEffect", apply)];

/// Gives each other creature -X/-X until end of turn, then its controller loses X life.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let x = cx.item.x;
    let others: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| p != src && !game.obj(p).phased_out && game.has_type(p, CardType::Creature))
        .collect();
    for p in others {
        boost(game, p, -x, -x, Duration::EndOfTurn);
    }
    lose_life(game, you, x);
    Some(())
}
