//! Jurin, Leading the Charge: "Whenever Jurin attacks, each creature you control attacking a player gets +1/+0 until
//! end of turn for each creature that player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("JurinLeadingTheCharge.HolgaRelentlessRagerPredicate", attacking_player),
    Handler::effect("JurinLeadingTheCharge.HolgaRelentlessRagerEffect", apply),
];

/// Matches creatures attacking a player (not a planeswalker or battle).
fn attacking_player(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    o.attacking.is_some() && o.attacking_pw.is_none()
}

/// Gives each creature you control attacking a player +1/+0 until end of turn for each creature that player controls.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let battlefield: Vec<ObjId> = game.battlefield.iter().copied().collect();
    for id in battlefield {
        let o = game.obj(id);
        if o.controller != you || o.phased_out || !game.has_type(id, CardType::Creature) {
            continue;
        }
        let Some(defender) = o.attacking else { continue };
        if o.attacking_pw.is_some() {
            continue;
        }
        let count = game
            .battlefield
            .iter()
            .copied()
            .filter(|&c| {
                game.obj(c).controller == defender && !game.obj(c).phased_out && game.has_type(c, CardType::Creature)
            })
            .count() as i32;
        if count > 0 {
            boost(game, id, count, 0, Duration::EndOfTurn);
        }
    }
    Some(())
}
