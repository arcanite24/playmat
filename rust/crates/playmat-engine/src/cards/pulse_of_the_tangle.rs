//! Pulse of the Tangle: "Create a 3/3 green Beast creature token. Then if an opponent controls more creatures than
//! you, return Pulse of the Tangle to its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PulseOfTheTangle.PulseOfTheTangleReturnToHandEffect", apply)];

/// Returns this spell to its owner's hand if an opponent controls more creatures than the controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let count_for = |seat: Seat| {
        game.battlefield
            .iter()
            .filter(|&&id| {
                let o = game.obj(id);
                o.controller == seat && !o.phased_out && game.has_type(id, CardType::Creature)
            })
            .count()
    };
    let mine = count_for(you);
    let more = game.opponents_of(you).into_iter().any(|opp| count_for(opp) > mine);
    if more {
        let src = cx.source_id();
        if game.obj(src).zone == Zone::Stack {
            game.move_to(src, Zone::Hand);
        }
    }
    Some(())
}
