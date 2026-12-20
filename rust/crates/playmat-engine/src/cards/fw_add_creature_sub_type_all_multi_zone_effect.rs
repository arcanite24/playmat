//! AddCreatureSubTypeAllMultiZoneEffect: adds a fixed or chosen creature subtype to matching creature permanents
//! you control, creature spells you control, and creature cards you own in other zones (Roshan, Hidden Magister;
//! Rukarumel, Biologist). Arcane Adaptation and Leyline of Transformation use their own per-card handlers.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "AddCreatureSubTypeAllMultiZoneEffect",
    affects,
    Layer::Type(added_type),
)
.in_any_zone()
.args(&[
    "filter",
    "one_of:filterSpells",
    "one_of:filterCards",
    "one_of:SubType.ASSASSIN",
])];

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    if cx.args.get(3).is_none() && game.obj(cx.source).chosen_type.is_none() {
        return false;
    }
    let o = game.obj(id);
    match o.zone {
        Zone::Battlefield => {
            if !cx.filters.is_empty() {
                cx.matches(game, 0, id)
            } else {
                o.controller == cx.controller && game.has_type(id, CardType::Creature)
            }
        }
        Zone::Stack => {
            game.stack.iter().any(|s| s.ability.is_none() && s.card == id && s.controller == cx.controller)
                && game.has_type(id, CardType::Creature)
        }
        _ => o.owner == cx.controller && game.has_type(id, CardType::Creature),
    }
}

fn added_type(game: &Game, cx: &StaticCx, _: ObjId) -> Vec<String> {
    match cx.args.get(3).map(String::as_str) {
        Some("SubType.ASSASSIN") => vec!["Assassin".to_string()],
        _ => game.obj(cx.source).chosen_type.iter().cloned().collect(),
    }
}
