//! Bilbo, Fellow Conspirator: "If you would create a Food token, instead create a Food token and a Treasure token."

use super::*;
use crate::state::StackItem;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "BilboFellowConspirator.BilboFellowConspiratorEffect",
    &[EventType::CreateToken],
    applies,
    replace_d,
)
.effects(&["new CreateTokenEffect(new TreasureToken())"])];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::CreateToken
        && ev.player == cx.controller
        && ev.token
            .as_ref()
            .is_some_and(|t| t.subtypes.iter().any(|s| s.eq_ignore_ascii_case("FOOD")))
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let amount = ev.amount.max(0);
    if amount == 0 {
        return Some(false);
    }
    let Some(EffectDef::CreateTokenEffect { token, .. }) = cx.effects.first() else {
        return Some(false);
    };
    let eff = EffectDef::CreateTokenEffect {
        token: token.clone(),
        amount: crate::card::Amount::Fixed(amount),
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
    let item = StackItem::spell(cx.source, cx.controller);
    apply_each_effect(game, d, &item, &[eff], &[], (cx.source, game.obj(cx.source).zcc));
    if d.stopped() {
        return None;
    }
    Some(false)
}
