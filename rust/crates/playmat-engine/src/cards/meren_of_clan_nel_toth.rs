//! Meren of Clan Nel Toth: "Whenever another creature you control dies, you get an experience counter. At the
//! beginning of your end step, choose target creature card in your graveyard. If that card's mana value is less than
//! or equal to the number of experience counters you have, return it to the battlefield. Otherwise, put it into your
//! hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MerenOfClanNelToth.MerenOfClanNelTothEffect", apply)];

/// Returns the targeted creature card from your graveyard to the battlefield if its mana value is at most your
/// experience counter count; otherwise puts it into your hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let experience: i32 =
        game.player(you).counters.iter().filter(|(k, _)| k == "experience").map(|(_, n)| *n).sum();
    let mv = game.obj(card).def.mana_value() as i32;
    if mv <= experience {
        put_onto_battlefield(game, d, card, you);
        if d.stopped() {
            return None;
        }
    } else {
        game.move_to(card, Zone::Hand);
    }
    Some(())
}
