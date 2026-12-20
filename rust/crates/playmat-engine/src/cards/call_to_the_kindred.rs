//! Call to the Kindred: "At the beginning of your upkeep, you may look at the top five cards of your library. If you
//! do, you may put a creature card that shares a creature type with enchanted creature from among them onto the
//! battlefield, then you put the rest of those cards on the bottom of your library in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CallToTheKindred.CallToTheKindredEffect", apply)];

/// Whether a card in a library shares a creature type with a permanent on the battlefield.
fn shares_creature_type(game: &Game, creature: ObjId, card: ObjId) -> bool {
    let c_obj = game.obj(creature);
    let c_def = &c_obj.def;
    let o_def = &game.obj(card).def;
    if let Some(replaced) = crate::rules::cards::set_subtypes(game, creature) {
        return replaced
            .iter()
            .any(|s| !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()) && game.has_subtype(card, s))
            || game
                .added_subtypes(creature)
                .iter()
                .any(|s| !crate::card::NON_CREATURE_TYPES.contains(s) && game.has_subtype(card, s));
    }
    if c_def.all_creature_types {
        return o_def.all_creature_types
            || o_def.subtypes.iter().any(|s| !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()));
    }
    if o_def.all_creature_types {
        return c_def.subtypes.iter().any(|s| !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()))
            || c_obj.creature_types.as_ref().is_some_and(|ts| !ts.is_empty())
            || !game.added_subtypes(creature).is_empty();
    }
    if let Some(types) = c_obj.creature_types.as_ref() {
        return types
            .iter()
            .any(|s| !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()) && game.has_subtype(card, s));
    }
    if game
        .added_subtypes(creature)
        .iter()
        .any(|s| !crate::card::NON_CREATURE_TYPES.contains(s) && game.has_subtype(card, s))
    {
        return true;
    }
    c_def
        .subtypes
        .iter()
        .any(|s| !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()) && game.has_subtype(card, s))
}

/// Looks at the top five cards of the library, lets the controller put a creature card sharing a creature type with
/// the enchanted creature onto the battlefield, and puts the rest on the bottom in any order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(creature) = game.attached(cx.source_id()) else { return Some(()) };
    let controller = cx.controller();
    let mut cards: Vec<ObjId> = game.player(controller).library.iter().take(5).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let possible: Vec<ObjId> = cards
        .iter()
        .copied()
        .filter(|c| game.has_type(*c, CardType::Creature) && shares_creature_type(game, creature, *c))
        .collect();
    if !possible.is_empty() {
        let picked = choose_cards(
            game,
            d,
            controller,
            &cards,
            &possible,
            0,
            1,
            "Put a creature card that shares a creature type with enchanted creature onto the battlefield",
        )?;
        if let Some(&card) = picked.first() {
            cards.retain(|c| *c != card);
            put_onto_battlefield(game, d, card, controller);
        }
    }
    if !put_cards(game, d, controller, &cards, crate::card::PutCards::BottomAny) {
        return None;
    }
    Some(())
}
