//! Xathrid Gorgon: "Deathtouch. {2}{B}, {T}: Put a petrification counter on target creature. It gains defender and
//! becomes a colorless artifact in addition to its other types. Its activated abilities can't be activated."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::rule(
    "XathridGorgon.XathridGorgonCantActivateEffect",
    Rule::CantUseActivatedAbilities(petrified),
)
.lasting()];

/// Matches upstream XMage `XathridGorgon.java` lines 88-90: `isInactive()` returns
/// `getTargetPointer().getFirst(game, source) != null`, so the restriction deactivates immediately and never blocks
/// activated abilities.
fn petrified(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    false
}
