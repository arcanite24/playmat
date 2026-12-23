//! Saddled Rimestag: "Saddled Rimestag gets +2/+2 as long as you had another creature enter the battlefield under
//! your control this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("SaddledRimestag.SaddledRimestagCondition", check)];

/// True if another creature instance (different `(id, zcc)` from this Rimestag) entered under `you`'s control this
/// turn. An earlier instance of the same card that left and returned counts as another creature.
fn check(game: &Game, you: Seat, source: ObjId) -> bool {
    let o = game.obj(source);
    if o.zone != Zone::Battlefield {
        return false;
    }
    let src_ref = (source, o.zcc);
    game.watch
        .entered
        .iter()
        .zip(game.watch.entered_permanents.iter())
        .any(|(&(_, _, is_creature, _), &(id, zcc, ctrl))| is_creature && ctrl == you && (id, zcc) != src_ref)
}
