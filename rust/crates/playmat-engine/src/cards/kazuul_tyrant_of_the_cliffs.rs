//! Kazuul, Tyrant of the Cliffs: "Whenever a creature an opponent controls attacks, if you're the defending player,
//! create a 3/3 red Ogre creature token unless that creature's controller pays {3}."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "KazuulTyrantOfTheCliffs.KazuulTyrantOfTheCliffsTriggeredAbility",
        "new AttackedByCreatureTriggeredAbility(new KazuulTyrantOfTheCliffsEffect(), false, SetTargetPointer.PLAYER, StaticFilters.FILTER_OPPONENTS_PERMANENT_CREATURE)",
        any_batch,
    ),
    Handler::effect("KazuulTyrantOfTheCliffs.KazuulTyrantOfTheCliffsEffect", apply).tokens(&["OgreToken"]),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(payer) = cx.player(0) else { return Some(()) };
    let cost = ManaCost { generic: 3, text: "{3}".into(), ..ManaCost::default() };
    // XMage's `KazuulTyrantOfTheCliffsEffect` calls `cost.pay(...)` directly (`GenericManaCost.canPay` is always true).
    let paid = pay_mana(game, d, payer, &cost);
    if d.stopped() {
        return None;
    }
    if !paid {
        cx.create_tokens(game, d, &cx.tokens[0], 1);
    }
    Some(())
}
