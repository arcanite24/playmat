//! Curse of Disturbance: "Whenever enchanted player is attacked, create a 2/2 black Zombie creature token. Each
//! opponent attacking that player does the same."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("CurseOfDisturbance.CurseOfDisturbanceEffect", apply).tokens(&["ZombieToken"])];

/// Each opponent attacking the enchanted player (directly, not a planeswalker) and this Aura's controller each create
/// a 2/2 black Zombie creature token.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let token = cx.tokens.first()?;
    let you = cx.controller();
    let src = game.obj(cx.source_id());
    let enchanted = if src.zone == Zone::Battlefield { src.attached_to_player } else { src.lki_attached_to_player };
    let Some(enchanted) = enchanted else { return Some(()) };
    let mut players: Vec<Seat> = Vec::new();
    for a in attackers(game) {
        let ao = game.obj(a);
        if ao.attacking == Some(enchanted) && ao.attacking_pw.is_none() {
            let p = ao.controller;
            if p != you && !game.player(p).lost && !game.is_ally(you, p) && !players.contains(&p) {
                players.push(p);
            }
        }
    }
    if !players.contains(&you) {
        players.push(you);
    }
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
    for p in players {
        cx.run_as(game, d, std::slice::from_ref(&e), p);
    }
    Some(())
}
