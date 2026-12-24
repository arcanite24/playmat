//! Sister of Silence: "Flash. Psychic Abomination - When Sister of Silence enters, counter target instant spell,
//! sorcery spell, activated ability, or triggered ability."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("SisterOfSilence.SisterOfSilencePredicate", instant_sorcery_or_ability)];

/// Matches activated or triggered abilities (whose source object is not in `Zone::Stack`, or stack abilities) and
/// instant or sorcery spells.
fn instant_sorcery_or_ability(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    if o.zone == Zone::Stack {
        o.is(CardType::Instant) || o.is(CardType::Sorcery)
    } else {
        true
    }
}
