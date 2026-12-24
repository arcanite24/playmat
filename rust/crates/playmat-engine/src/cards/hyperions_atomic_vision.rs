//! Hyperion's Atomic Vision: "As an additional cost to cast this spell, you may behold a Hero. Destroy target tapped
//! creature. If a Hero was beheld, scry 2."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("HyperionsAtomicVision.BeheldHeroCondition", hero_beheld)];

fn hero_beheld(game: &Game, _you: Seat, source: ObjId) -> bool {
    game.resolving_item
        .as_ref()
        .is_some_and(|i| i.card == source && i.kicked)
        || game.obj(source).kicked
}
