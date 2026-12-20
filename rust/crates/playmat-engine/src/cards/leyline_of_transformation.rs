//! Leyline of Transformation: "As Leyline of Transformation enters, choose a creature type. Creatures you control
//! are the chosen type in addition to their other types. The same is true for creature spells you control and creature
//! cards you own that aren't on the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "LeylineOfTransformation.AddCreatureSubTypeAllMultiZoneEffect",
    affects,
    Layer::Type(chosen_type),
)
.in_any_zone()];

/// Matches creature permanents you control, creature spells you control, and creature cards you own in other zones.
fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    if game.obj(cx.source).chosen_type.is_none() {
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

/// The creature type chosen as Leyline of Transformation entered.
fn chosen_type(game: &Game, cx: &StaticCx, _: ObjId) -> Vec<String> {
    game.obj(cx.source).chosen_type.iter().cloned().collect()
}
