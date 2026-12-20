//! Thalia's Geistcaller: "Lifelink. Whenever you cast a spell from your graveyard, create a 1/1 white Spirit
//! creature token with flying. Sacrifice a Spirit: Thalia's Geistcaller gains indestructible until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ThaliasGeistcaller.ThaliasGeistcallerTriggeredAbility",
    "new SpellCastControllerTriggeredAbility(new CreateTokenEffect(new SpiritWhiteToken()), false)",
    from_graveyard,
)];

/// Matches `SPELL_CAST` when the spell was cast from the graveyard. Guarded on resolution because Java has no
/// intervening-if check.
fn from_graveyard(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    item.cast_spell.is_some_and(|spell| game.obj(spell).cast_from == Some(Zone::Graveyard))
}
