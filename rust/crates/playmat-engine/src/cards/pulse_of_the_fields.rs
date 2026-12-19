//! Pulse of the Fields: "You gain 4 life. Then if an opponent has more life than you, return Pulse of the Fields to
//! its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PulseOfTheFields.PulseOfTheFieldsReturnToHandEffect", apply)];

/// Returns this spell to its owner's hand if any living player in range has more life than the controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let my_life = game.player(you).life;
    let more = (0..game.seats()).any(|p| !game.player(p).lost && game.player(p).life > my_life);
    if more {
        let src = cx.source_id();
        if game.obj(src).zone == Zone::Stack {
            game.move_to(src, Zone::Hand);
        }
    }
    Some(())
}
