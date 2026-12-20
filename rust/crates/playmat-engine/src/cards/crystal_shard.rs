//! Crystal Shard: "{3}, {T} or {U}, {T}: Return target creature to its owner's hand unless its controller pays {1}."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("CrystalShard.CrystalShardEffect", apply)];

/// Asks target creature's controller whether to pay {1}; if they decline or fail to pay, returns it to its owner's
/// hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let payer = game.obj(target).controller;
    let message = format!(
        "Pay {{1}}? (Otherwise {} will be returned to its owner's hand)",
        game.obj(target).name()
    );
    let mut paid = false;
    if choose_use(game, d, payer, &message)? {
        paid = pay_mana(game, d, payer, &ManaCost::parse("{1}").ok()?);
        if d.stopped() {
            return None;
        }
    }
    if !paid && game.obj(target).zone == Zone::Battlefield {
        game.move_to(target, Zone::Hand);
    }
    Some(())
}
