//! Flesh Carver: "When Flesh Carver dies, create an X/X black Horror creature token, where X is Flesh Carver's
//! power." (`FleshCarverAbility`, `FleshCarverEffect`)

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger("FleshCarver.FleshCarverAbility", "new DiesSourceTriggeredAbility(new FleshCarverEffect(), false)", any_batch),
    Handler::effect("FleshCarver.FleshCarverEffect", apply).tokens(&["HorrorXXBlackToken"]),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x = cx.item.lki_power.unwrap_or_else(|| game.obj(cx.source_id()).def.power);
    let Some(base) = cx.tokens.first() else { return Some(()) };
    let mut token = base.clone();
    token.power = x;
    token.toughness = x;
    let e = EffectDef::CreateTokenEffect {
        token,
        amount: Amount::Fixed(1),
        tapped_and_attacking: false,
        tapped: false,
        attacking: false,
        sacrifice_at_end_of_combat: false,
        sacrifice_at_next_end_step: false,
        haste_until_end_of_turn: false,
        also: None,
        additional_tokens: Vec::new(),
        attach_source: None,
    };
    cx.run(game, d, &[e]);
    if d.stopped() {
        return None;
    }
    Some(())
}
