//! Seizures: "Whenever enchanted creature becomes tapped, Seizures deals 3 damage to that
//! creature's controller unless that player pays {3}."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("Seizures.SeizuresEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((enc, _)) = game.obj(cx.source_id()).attached_to else { return Some(()) };
    let player = game.obj(enc).controller;
    let cost = ManaCost::parse("{3}").unwrap_or_default();
    if choose_use(game, d, player, "Pay {3} to avoid damage?")? {
        if pay_mana(game, d, player, &cost) {
            return Some(());
        }
        if d.stopped() {
            return None;
        }
    }
    deal_damage(game, cx.source_id(), Target::Player(player), 3, false);
    Some(())
}
