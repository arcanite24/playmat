//! Wing Storm: "Wing Storm deals damage to each player equal to twice the number of creatures with flying that player
//! controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WingStorm.WingStormEffect", apply)];

/// Deals damage to each player equal to twice the number of creatures with flying they control.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    for k in 0..seats {
        let p = (you + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let amount = game
            .battlefield
            .iter()
            .filter(|&&o| {
                game.obj(o).controller == p
                    && game.has_type(o, CardType::Creature)
                    && game.has_ability(o, &AbilityDef::FlyingAbility)
            })
            .count() as i32;
        if amount > 0 {
            deal_damage(game, cx.source_id(), Target::Player(p), amount * 2, false);
        }
    }
    Some(())
}
