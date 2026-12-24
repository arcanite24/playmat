//! Tempting Contract: "At the beginning of your upkeep, each opponent may create a Treasure token. For each opponent who
//! does, you create a Treasure token."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TemptingContract.TemptingContractEffect", apply).tokens(&["TreasureToken"]),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let mut counter = 0i32;
    for opp in game.opponents_of(you) {
        if !choose_use(game, d, opp, "Create a Treasure token?")? {
            continue;
        }
        let before = game.objs.len();
        let e = EffectDef::CreateTokenEffect {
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
        cx.run_as(game, d, &[e], opp);
        if d.stopped() {
            return None;
        }
        if game.objs.len() > before {
            counter += 1;
        }
    }
    if counter > 0 {
        cx.create_tokens(game, d, token, counter);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
