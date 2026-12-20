//! Benevolent Offering:
//! "Choose an opponent. You and that player each create three 1/1 white Spirit creature tokens with flying.
//! Choose an opponent. You gain 2 life for each creature you control and that player gains 2 life for each creature
//! they control."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("BenevolentOffering.BenevolentOfferingEffect1", apply_tokens).tokens(&["SpiritWhiteToken"]),
    Handler::effect("BenevolentOffering.BenevolentOfferingEffect2", apply_life),
];

/// `new TargetOpponent(true)` chosen with `target.choose(...)` (always prompts via `Query::Target` even when only
/// one opponent remains). Returns `None` if the decider stopped, or `Some(None)` if no opponent remains.
fn choose_opponent_choice(game: &mut Game, d: &mut dyn Decider, controller: Seat) -> Option<Option<Seat>> {
    let opps: Vec<Seat> = (0..game.seats()).filter(|s| *s != controller && !game.player(*s).lost).collect();
    if opps.is_empty() {
        return Some(None);
    }
    let prev = game.choosing_player;
    game.choosing_player = true;
    let q = Query::Target { players: opps.clone(), objs: Vec::new(), required: true };
    let picked = loop {
        match ask(game, d, controller, &q) {
            Answer::Player(p) if opps.contains(&p) => break Some(p),
            Answer::Stop => {
                game.choosing_player = prev;
                return None;
            }
            _ => {}
        }
        if d.stopped() {
            game.choosing_player = prev;
            return None;
        }
    };
    game.choosing_player = prev;
    Some(picked)
}

/// Chosen opponent creates three 1/1 white Spirit tokens with flying, then the controller creates three.
fn apply_tokens(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = choose_opponent_choice(game, d, cx.controller())? else { return Some(()) };
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let create_opp = EffectDef::CreateTokenTargetEffect {
        token: token.clone(),
        amount: Some(crate::card::Amount::Fixed(3)),
        tapped: false,
    };
    cx.run_on(game, d, &[create_opp], vec![Target::Player(opp)]);
    cx.create_tokens(game, d, token, 3);
    Some(())
}

/// Controller gains 2 life for each creature they control, then the chosen opponent gains 2 life for each creature
/// they control.
fn apply_life(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let Some(opp) = choose_opponent_choice(game, d, controller)? else { return Some(()) };
    let ctrl_count = game
        .battlefield
        .iter()
        .filter(|id| game.obj(**id).controller == controller && game.has_type(**id, CardType::Creature))
        .count() as i32;
    gain_life(game, controller, ctrl_count * 2);
    let opp_count = game
        .battlefield
        .iter()
        .filter(|id| game.obj(**id).controller == opp && game.has_type(**id, CardType::Creature))
        .count() as i32;
    gain_life(game, opp, opp_count * 2);
    Some(())
}
