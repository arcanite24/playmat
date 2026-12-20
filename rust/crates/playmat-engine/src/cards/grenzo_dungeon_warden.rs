//! Grenzo, Dungeon Warden: "Grenzo, Dungeon Warden enters the battlefield with X +1/+1 counters on it. {2}: Put the
//! bottom card of your library into your graveyard. If it's a creature card with power less than or equal to Grenzo's
//! power, put it onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GrenzoDungeonWarden.GrenzoDungeonWardenEffect", apply)];

/// Moves the bottom card of your library to your graveyard; if it is a creature card with power <= Grenzo's power
/// (or LKI power if Grenzo left the battlefield), puts it onto the battlefield under your control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = game.player(you).library.last().copied() else { return Some(()) };
    game.move_to(card, Zone::Graveyard);
    if !game.has_type(card, CardType::Creature) {
        return Some(());
    }
    let src = cx.source_id();
    let grenzo_power =
        if cx.source_on_battlefield(game) { Some(game.power_toughness(src).0) } else { game.obj(src).power_lki };
    if let Some(gp) = grenzo_power {
        if game.power_toughness(card).0 <= gp && game.obj(card).zone == Zone::Graveyard {
            put_onto_battlefield(game, d, card, you);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
