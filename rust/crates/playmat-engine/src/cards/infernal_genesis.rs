//! Infernal Genesis: "At the beginning of each player's upkeep, that player mills a card. Then they create X 1/1
//! black Minion creature tokens, where X is the milled card's mana value."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("InfernalGenesis.InfernalGenesisEffect", apply).tokens(&["MinionToken"])];

/// Active/target player mills a card, then creates that many 1/1 black Minion tokens equal to its mana value.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else {
        return Some(());
    };
    let Some(card) = game.player(player).library.first().copied() else {
        return Some(());
    };
    note(game, EventKind::Milled, Some(player), None, None, 1);
    game.move_to(card, Zone::Graveyard);
    let cmc = game.obj(card).def.mana_value() as i32;
    if cmc > 0 {
        let e = EffectDef::CreateTokenEffect {
            token: cx.tokens[0].clone(),
            amount: crate::card::Amount::Fixed(cmc),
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
        cx.run_as(game, d, &[e], player);
    }
    Some(())
}
