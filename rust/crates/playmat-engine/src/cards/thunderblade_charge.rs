//! Thunderblade Charge: "Whenever one or more creatures you control deal combat damage to a player, if Thunderblade
//! Charge is in your graveyard, you may pay {2}{R}{R}{R}. If you do, you may cast it without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ThunderbladeCharge.ThunderbladeChargeCastEffect", apply)];

/// If the source card is still in the graveyard, offers to cast it without paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if game.obj(src).zone != Zone::Graveyard {
        return Some(());
    }
    let message = format!("Cast spell without paying its mana cost ({})?", log::object(game, src));
    if choose_use(game, d, you, &message)? {
        cast_free(game, d, you, src);
    }
    Some(())
}
