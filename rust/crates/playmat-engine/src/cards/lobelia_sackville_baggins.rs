//! Lobelia Sackville-Baggins: "When Lobelia Sackville-Baggins enters, exile target creature card from an opponent's
//! graveyard that was put there from the battlefield this turn, then create X Treasure tokens, where X is the exiled
//! card's power."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("LobeliaSackvilleBaggins.LobeliaSackvilleBagginsEffect", apply).tokens(&["TreasureToken"])];

/// Exiles the targeted creature card from the graveyard and creates Treasure tokens equal to its power.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let power = game.obj(card).def.power;
    game.move_to(card, Zone::Exile);
    if power > 0 {
        if let Some(tok) = cx.tokens.first() {
            cx.create_tokens(game, d, tok, power);
        }
    }
    Some(())
}
