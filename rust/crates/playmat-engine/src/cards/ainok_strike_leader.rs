//! Ainok Strike Leader: "Whenever you attack with this creature and/or your commander, for each opponent, create a
//! 1/1 red Goblin creature token that's tapped and attacking that player."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("AinokStrikeLeader.AinokStrikeLeaderPredicate", is_self_or_commander),
    Handler::effect("AinokStrikeLeader.AinokStrikeLeaderEffect", apply).tokens(&["GoblinToken"]),
];

fn is_self_or_commander(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    if let Some(src) = source {
        if id == src {
            return true;
        }
    }
    game.obj(id).is_commander
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let opponents: Vec<Seat> = (1..seats)
        .map(|offset| (you + offset) % seats)
        .filter(|&s| !game.player(s).lost)
        .collect();
    for opp in opponents {
        let before_len = game.battlefield.len();
        let e = EffectDef::CreateTokenEffect {
            token: cx.tokens[0].clone(),
            amount: crate::card::Amount::Fixed(1),
            tapped_and_attacking: true,
            tapped: false,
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
        // In multiplayer, point the newly created token(s) at this specific opponent.
        if seats > 2 && game.battlefield.len() > before_len {
            let created: Vec<ObjId> = game.battlefield[before_len..].to_vec();
            for id in created {
                if game.obj(id).token && game.obj(id).attacking.is_some() {
                    game.obj_mut(id).attacking = Some(opp);
                }
            }
        }
    }
    Some(())
}
