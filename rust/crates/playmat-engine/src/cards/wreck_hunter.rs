//! Wreck Hunter: "When Wreck Hunter enters the battlefield, choose target player. You create a tapped Powerstone
//! token for each nonland card in that player's graveyard that was put there from the battlefield this turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("WreckHunter.WreckHunterEffect", apply).tokens(&["PowerstoneToken"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else {
        return Some(());
    };
    let count = game
        .player(target_player)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| {
            !game.obj(c).is(CardType::Land)
                && game.watch.to_graveyard.iter().any(|&(id, zcc, from_bf)| from_bf && id == c && zcc == game.obj(c).zcc)
        })
        .count() as i32;
    if count > 0 {
        if let Some(token) = cx.tokens.first() {
            let e = EffectDef::CreateTokenEffect {
                token: token.clone(),
                amount: crate::card::Amount::Fixed(count),
                tapped_and_attacking: false,
                tapped: true,
                attacking: false,
                sacrifice_at_end_of_combat: false,
                sacrifice_at_next_end_step: false,
                haste_until_end_of_turn: false,
                also: None,
                additional_tokens: Vec::new(),
                attach_source: None,
            };
            cx.run(game, d, &[e]);
        }
    }
    Some(())
}
