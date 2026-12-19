//! Soul Barrier: "Whenever an opponent casts a creature spell, Soul Barrier deals 2 damage to that player unless
//! they pay {2}."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("SoulBarrier.SoulBarrierEffect", apply)];

/// Offers the casting opponent the option to pay {2}; if they decline or do not pay, deals 2 damage to them.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let cost = ManaCost { generic: 2, ..ManaCost::default() };
    let msg = "Pay {2} to prevent Soul Barrier from dealing 2 damage to you?";
    let paid = choose_use(game, d, player, msg)? && pay_mana(game, d, player, &cost);
    if d.stopped() {
        return None;
    }
    if !paid {
        deal_damage(game, cx.source_id(), Target::Player(player), 2, false);
    }
    Some(())
}
