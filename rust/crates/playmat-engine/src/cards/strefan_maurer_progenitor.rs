//! Strefan, Maurer Progenitor:
//! - "At the beginning of your end step, create a Blood token for each player who lost life this turn."
//!   (`StrefanMaurerProgenitorNumberPlayersLostLifeDynamicValue`)
//! - "Whenever Strefan attacks, you may sacrifice two Blood tokens. If you do, you may put a Vampire card from
//!   your hand onto the battlefield tapped and attacking. It gains indestructible until end of turn."
//!   (`StrefanMaurerProgenitorPlayVampireEffect`)

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::value(
        "StrefanMaurerProgenitor.StrefanMaurerProgenitorNumberPlayersLostLifeDynamicValue",
        players_who_lost_life,
    ),
    Handler::effect(
        "StrefanMaurerProgenitor.StrefanMaurerProgenitorPlayVampireEffect",
        play_vampire,
    ),
];

fn players_who_lost_life(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    (0..game.seats()).filter(|&p| game.player(p).life_lost > 0).count() as i32
}

fn play_vampire(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let vampires: Vec<ObjId> = game
        .player(you)
        .hand
        .iter()
        .copied()
        .filter(|&c| game.obj(c).def.subtypes.iter().any(|s| s == "Vampire"))
        .collect();
    if vampires.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(
        game,
        d,
        you,
        &vampires,
        &vampires,
        0,
        1,
        "Vampire card from your hand to put onto the battlefield tapped and attacking",
    )?;
    let Some(&card) = chosen.first() else { return Some(()) };
    put_onto_battlefield(game, d, card, you);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield {
        let defender = game.opponent(you);
        let pw = choose_defender(game, d, you, defender)?;
        let o = game.obj_mut(card);
        o.tapped = true;
        o.attacking = Some(defender);
        o.attacking_pw = pw;
        join_combat(game, card);
        grant(game, card, &AbilityDef::IndestructibleAbility);
    }
    Some(())
}
