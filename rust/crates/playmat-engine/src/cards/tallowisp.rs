//! Tallowisp: "Whenever you cast a Spirit or Arcane spell, you may search your library for an Aura card with enchant
//! creature, reveal it, and put it into your hand. If you do, shuffle."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("Tallowisp.TallowispAbilityPredicate", has_enchant_creature)];

fn has_enchant_creature(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let def = &game.obj(id).def;
    if !def.abilities.contains(&AbilityDef::EnchantAbility) {
        return false;
    }
    matches!(
        def.spell.targets.as_slice(),
        [TargetDef::TargetPermanent { filter, .. }] if filter.0.as_slice() == [Pred::Type { t: CardType::Creature }]
    )
}
