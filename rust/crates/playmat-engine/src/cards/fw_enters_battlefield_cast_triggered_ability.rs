//! `EntersBattlefieldCastTriggeredAbility(zone, effect, filter, optional, setTargetPointer, mustCast)`:
//! triggers when a permanent matching `filter` enters under your control if it wasn't cast.
//! Both cards in Mage.Sets using this class (Preston, the Vanisher; Rapid Augmenter) pass `mustCast = false`.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "EntersBattlefieldCastTriggeredAbility",
    "new EntersBattlefieldAllTriggeredAbility($0, $1, $2, $3, $4) /* $5 */",
    wasnt_cast,
)];

fn wasnt_cast(game: &Game, item: &StackItem) -> bool {
    let Some(id) = item.entering else {
        return false;
    };
    let o = game.obj(id);
    o.controller == item.controller && o.entered_from != Some(Zone::Stack)
}
