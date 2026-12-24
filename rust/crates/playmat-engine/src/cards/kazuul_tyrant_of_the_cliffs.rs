//! Kazuul, Tyrant of the Cliffs: "Whenever a creature an opponent controls attacks, if you're the defending player,
//! create a 3/3 red Ogre creature token unless that creature's controller pays {3}."

use super::*;
use crate::card::CostDef;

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
    let cost = [CostDef::ManaCost { cost: "{3}".into() }];
    let paid = pay_unless(game, d, payer, cx.source_id(), &cost, Some("Pay {3}?"))?;
    if !paid {
        cx.create_tokens(game, d, &cx.tokens[0], 1);
    }
    Some(())
}
