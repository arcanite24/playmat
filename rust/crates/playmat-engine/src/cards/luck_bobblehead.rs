//! Luck Bobblehead: "{1}, {T}: Roll X six-sided dice, where X is the number of Bobbleheads you control. Create a
//! tapped Treasure token for each even result. If you rolled 6 exactly seven times, you win the game."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("LuckBobblehead.LuckBobbleheadEffect", apply).tokens(&["TreasureToken"])];

/// Rolls one d6 per Bobblehead controlled, creates a tapped Treasure per even result, and wins the game on exactly
/// seven 6s.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let count = game
        .battlefield
        .iter()
        .filter(|&&p| game.obj(p).controller == you && game.has_subtype(p, "Bobblehead"))
        .count() as i32;
    if count <= 0 {
        return Some(());
    }
    let mut evens = 0i32;
    let mut sixes = 0i32;
    for _ in 0..count {
        let r = roll_die(game, you, 6, src);
        if r > 0 && r % 2 == 0 {
            evens += 1;
        }
        if r == 6 {
            sixes += 1;
        }
    }
    if evens > 0 {
        if let Some(token) = cx.tokens.first() {
            let e = EffectDef::CreateTokenEffect {
                token: token.clone(),
                amount: Amount::Fixed(evens),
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
            if d.stopped() {
                return None;
            }
        }
    }
    if sixes == 7 {
        win_game(game, you);
    }
    Some(())
}
