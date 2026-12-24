//! Jolene, the Plunder Queen: "Whenever a player attacks one or more of your opponents, that attacking player creates
//! a Treasure token."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "JoleneThePlunderQueen.JoleneThePlunderQueenTriggeredAbility",
        "new AureliaTheLawAboveTriggeredAbility(new JoleneTreasureEffect(), 1)",
        attacks_your_opponent,
    ),
    Handler::effect("JoleneThePlunderQueen.JoleneTreasureEffect", create_treasure)
        .tokens(&["TreasureToken"]),
];

fn attacks_your_opponent(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    game.battlefield.iter().any(|&a| {
        let o = game.obj(a);
        o.attacking.is_some_and(|def| def != t.controller)
    })
}

fn create_treasure(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(attacker) = game.active else { return Some(()) };
    let eff = EffectDef::CreateTokenEffect {
        token: cx.tokens[0].clone(),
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
    cx.run_as(game, d, &[eff], attacker);
    Some(())
}
