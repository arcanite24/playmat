//! Price of Progress: "Price of Progress deals damage to each player equal to twice the number of nonbasic lands
//! that player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PriceOfProgress.PriceOfProgressEffect", apply)];

/// Deals damage to each player in turn order equal to twice their nonbasic land count.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    for k in 0..seats {
        let p = (you + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let n = game
            .battlefield
            .iter()
            .filter(|&&id| {
                game.obj(id).controller == p
                    && game.has_type(id, CardType::Land)
                    && !game.has_supertype(id, "BASIC")
            })
            .count() as i32;
        if n > 0 {
            deal_damage(game, cx.source_id(), Target::Player(p), n * 2, false);
        }
    }
    Some(())
}
