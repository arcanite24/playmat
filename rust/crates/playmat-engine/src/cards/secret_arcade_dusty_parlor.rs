//! Secret Arcade // Dusty Parlor:
//! - Secret Arcade: "Nonland permanents you control and permanent spells you control are enchantments in addition to
//!   their other types."
//! - Dusty Parlor: "Whenever you cast an enchantment spell, put a number of +1/+1 counters equal to that spell's mana
//!   value on up to one target creature."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::continuous(
        "SecretArcadeDustyParlor.SecretArcadeEffect",
        nonland_permanent_or_permanent_spell,
        Layer::CardType(add_enchantment),
    )
    .in_any_zone(),
    Handler::value("SecretArcadeDustyParlor.DustyParlorValue", dusty_parlor_value),
];

/// Matches nonland permanents you control on the battlefield and permanent spells you control on the stack.
fn nonland_permanent_or_permanent_spell(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    let o = game.obj(id);
    match o.zone {
        Zone::Battlefield => o.controller == cx.controller && !game.has_type(id, CardType::Land),
        Zone::Stack => game.stack.iter().any(|s| {
            s.card == id
                && s.ability.is_none()
                && s.controller == cx.controller
                && s.def.as_deref().unwrap_or(&*o.def).is_permanent_card()
        }),
        _ => false,
    }
}

fn add_enchantment(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Enchantment]
}

/// Returns the mana value of the spell that triggered Dusty Parlor.
fn dusty_parlor_value(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.resolving_item
        .as_ref()
        .and_then(|i| i.cast_spell)
        .map_or(0, |s| game.obj(s).def.mana_value() as i32)
}
