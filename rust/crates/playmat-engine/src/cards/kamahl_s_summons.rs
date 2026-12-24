//! Kamahl's Summons: "Each player may reveal any number of creature cards from their hand. Then each player creates
//! a 2/2 green Bear creature token for each card they revealed this way."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("KamahlsSummons.KamahlsSummonsEffect", apply).tokens(&["BearToken"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let players: Vec<Seat> = (0..n).map(|i| (you + i) % n).filter(|&p| !game.player(p).lost).collect();
    let mut revealed_counts: Vec<(Seat, i32)> = Vec::new();
    for p in players {
        let creatures: Vec<ObjId> = game
            .player(p)
            .hand
            .iter()
            .copied()
            .filter(|&c| game.obj(c).is(CardType::Creature))
            .collect();
        if !creatures.is_empty() {
            let chosen = choose_cards_rounds(game, d, p, &creatures, 0, creatures.len())?;
            if !chosen.is_empty() {
                let cards = chosen.iter().map(|&c| (c, game.obj(c).zone)).collect();
                game.revealed.push(crate::state::Revealed {
                    source: cx.source_id(),
                    zcc: cx.source.1,
                    paren: false,
                    cards,
                });
            }
            revealed_counts.push((p, chosen.len() as i32));
        }
    }
    for (p, count) in revealed_counts {
        if count > 0 {
            let e = EffectDef::CreateTokenEffect {
                token: cx.tokens[0].clone(),
                amount: crate::card::Amount::Fixed(count),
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
            cx.run_as(game, d, &[e], p);
        }
    }
    Some(())
}
