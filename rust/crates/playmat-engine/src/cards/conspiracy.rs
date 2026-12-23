//! Conspiracy: "As Conspiracy enters the battlefield, choose a creature type. Creature cards you own that aren't on
//! the battlefield, creature spells you control, and creatures you control are the chosen type."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "Conspiracy.ConspiracyEffect",
    affects,
    Layer::SetSubTypes(set_subtypes),
)
.in_any_zone()];

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield || game.obj(cx.source).chosen_type.is_none() {
        return false;
    }
    let o = game.obj(id);
    match o.zone {
        Zone::Battlefield => o.controller == cx.controller && game.has_type(id, CardType::Creature),
        Zone::Stack => {
            game.stack.iter().any(|s| s.ability.is_none() && s.card == id && s.controller == cx.controller)
                && game.has_type(id, CardType::Creature)
        }
        _ => o.owner == cx.controller && game.has_type(id, CardType::Creature),
    }
}

fn set_subtypes(game: &Game, cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let chosen = game.obj(cx.source).chosen_type.as_ref()?;
    let mut subs: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| crate::card::NON_CREATURE_TYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    if !subs.contains(chosen) {
        subs.push(chosen.clone());
    }
    Some(subs)
}
