//! Mtenda Lion: "Whenever Mtenda Lion attacks, defending player may pay {U}. If that player does, prevent all combat
//! damage that would be dealt by Mtenda Lion this turn."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("MtendaLion.MtendaLionEffect", apply)];

/// Offers the defending player the option to pay {U} to prevent all combat damage dealt by this creature this turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(defender) = game.obj(cx.source_id()).attacking else {
        return Some(());
    };
    if game.player(defender).lost {
        return Some(());
    }
    if !choose_use(game, d, defender, "Pay {U} to prevent damage?")? {
        return Some(());
    }
    let cost = ManaCost { colored: [0, 1, 0, 0, 0], text: "{U}".into(), ..ManaCost::default() };
    if !pay_mana(game, d, defender, &cost) {
        if d.stopped() {
            return None;
        }
        return Some(());
    }
    let turn = game.turn;
    game.prevent_combat_from.retain(|(_, _, t)| *t == turn);
    game.prevent_combat_from.push((cx.source_id(), cx.source.1, turn));
    Some(())
}
