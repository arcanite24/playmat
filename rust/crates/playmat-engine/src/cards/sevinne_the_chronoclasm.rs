//! Sevinne, the Chronoclasm:
//! - "Prevent all damage that would be dealt to Sevinne, the Chronoclasm."
//! - "Whenever you cast your first instant or sorcery spell from your graveyard each turn, copy that spell. You may
//!   choose new targets for the copy."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "SevinneTheChronoclasm.SevinneTheChronoclasmTriggeredAbility",
    "new SpellCastControllerTriggeredAbility(new CopyTargetStackObjectEffect(true), StaticFilters.FILTER_SPELL_INSTANT_OR_SORCERY, false, SetTargetPointer.SPELL)",
    first_from_graveyard,
)];

fn first_from_graveyard(game: &Game, t: &StackItem) -> bool {
    let Some(spell) = t.cast_spell else {
        return false;
    };
    let first = game.watch.spells.iter().find(|s| {
        if s.caster != t.controller || s.from != Some(Zone::Graveyard) {
            return false;
        }
        let def = &game.obj(s.card).def;
        def.is(CardType::Instant) || def.is(CardType::Sorcery)
    });
    first.is_some_and(|s| s.card == spell)
}
