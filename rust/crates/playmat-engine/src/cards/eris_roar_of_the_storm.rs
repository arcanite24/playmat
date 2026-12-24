//! Eris, Roar of the Storm: "Eris's power and toughness are each equal to the number of different mana values among
//! instant and sorcery cards in your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("ErisRoarOfTheStormValue", different_mana_values)];

fn different_mana_values(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let mut values = Vec::new();
    for &id in &game.player(you).graveyard {
        let object = game.obj(id);
        if (game.has_type(id, CardType::Instant) || game.has_type(id, CardType::Sorcery))
            && !values.contains(&object.def.mana_value())
        {
            values.push(object.def.mana_value());
        }
    }
    values.len() as i32
}
