//! Gor Muldrak, Amphinologist: "At the beginning of your end step, each player who controls the fewest creatures
//! creates a 4/3 blue Salamander Warrior creature token."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("GorMuldrakAmphinologist.GorMuldrakAmphinologistEffect", apply).tokens(&["SalamanderWarriorToken"])];

/// Counts creatures per living player and gives a Salamander Warrior token to each player tied for the fewest.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let players: Vec<Seat> = (0..seats).map(|k| (you + k) % seats).filter(|&s| !game.player(s).lost).collect();
    if players.is_empty() {
        return Some(());
    }
    let mut counts: Vec<(Seat, usize)> = players.into_iter().map(|s| (s, 0)).collect();
    for &p in game.battlefield.iter() {
        if game.has_type(p, CardType::Creature) {
            let ctrl = game.obj(p).controller;
            if let Some((_, c)) = counts.iter_mut().find(|(s, _)| *s == ctrl) {
                *c += 1;
            }
        }
    }
    let min_count = counts.iter().map(|(_, c)| *c).min().unwrap_or(0);
    let token_effect = EffectDef::CreateTokenEffect {
        token: cx.tokens[0].clone(),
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
    for (s, c) in counts {
        if c <= min_count {
            cx.run_as(game, d, std::slice::from_ref(&token_effect), s);
        }
    }
    Some(())
}
