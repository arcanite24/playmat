//! Contraband Livestock: "Exile target creature, then roll a d20. 1-9 | That creature's controller creates a 4/4
//! green Ox creature token. 10-19 | That creature's controller creates a 2/2 green Boar creature token. 20 | That
//! creature's controller creates a 0/1 white Goat creature token."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "ContrabandLivestock.ContrabandLivestockEffect",
    apply,
)
.tokens(&["OxGreenToken", "Boar2Token", "GoatToken"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let ctrl = game.obj(target).controller;
    game.move_to(target, Zone::Exile);
    let roll = roll_die(game, cx.controller(), 20, cx.source_id());
    let token = if roll <= 9 {
        &cx.tokens[0]
    } else if roll <= 19 {
        &cx.tokens[1]
    } else {
        &cx.tokens[2]
    };
    let e = EffectDef::CreateTokenEffect {
        token: token.clone(),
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
    cx.run_as(game, d, &[e], ctrl);
    (!d.stopped()).then_some(())
}
