//! Worldwalker Helm: "If you would create one or more artifact tokens, instead create those tokens plus an
//! additional Map token."

use super::*;
use crate::state::StackItem;

const ACTIVE_KEY: &str = "WorldwalkerHelm.active";

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "WorldwalkerHelm.WorldwalkerHelmReplacementEffect",
    &[EventType::CreateToken],
    applies,
    replace_d,
)
.effects(&["new CreateTokenEffect(new MapToken())"])];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    game.get_game_watch(ACTIVE_KEY, ObjId(0)) == 0
        && ev.kind == EventType::CreateToken
        && ev.player == cx.controller
        && ev.amount > 0
        && ev.token.as_ref().is_some_and(|t| t.types.contains(&CardType::Artifact))
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    if ev.amount <= 0 {
        return Some(false);
    }
    let Some(EffectDef::CreateTokenEffect { token, .. }) = cx.effects.first() else {
        return Some(false);
    };
    let eff = EffectDef::CreateTokenEffect {
        token: token.clone(),
        amount: crate::card::Amount::Fixed(1),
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
    // Guard against recursive replacement on the bonus Map token itself while keeping other token replacements active.
    game.set_game_watch(ACTIVE_KEY, ObjId(0), 1);
    apply_each_effect(game, d, &item, &[eff], &[], (cx.source, game.obj(cx.source).zcc));
    game.set_game_watch(ACTIVE_KEY, ObjId(0), 0);
    if d.stopped() {
        return None;
    }
    Some(false)
}
