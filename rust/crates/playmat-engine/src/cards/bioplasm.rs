//! Bioplasm: "Whenever Bioplasm attacks, exile the top card of your library. If it's a creature card, Bioplasm gets
//! +X/+Y until end of turn, where X is the exiled creature card's power and Y is its toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Bioplasm.BioplasmEffect", apply)];

/// Exiles the top card of the controller's library; if it is a creature card, boosts Bioplasm by its power and
/// toughness until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = game.player(you).library.first().copied() else { return Some(()) };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile && game.has_type(card, CardType::Creature) && cx.source_on_battlefield(game) {
        let (p, t) = game.power_toughness(card);
        boost(game, cx.source_id(), p, t, Duration::EndOfTurn);
    }
    Some(())
}
