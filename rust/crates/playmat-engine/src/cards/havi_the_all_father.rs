//! Havi, the All-Father: "Sage Project: Whenever Havi or another legendary creature you control dies, return target
//! legendary creature card with lesser mana value from your graveyard to the battlefield tapped."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("HaviTheAllFather.HaviTheAllFatherPredicate", lesser_than_died)];

fn lesser_than_died(game: &Game, you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else {
        return false;
    };
    let item = game
        .resolving_item
        .as_ref()
        .filter(|i| i.card == src && i.ability.is_some())
        .or_else(|| game.stack.last().filter(|i| i.card == src && i.ability.is_some()));
    let died = item.and_then(|i| i.died.map(|(o, _)| o)).or_else(|| {
        game.watch
            .left_battlefield
            .iter()
            .rev()
            .find(|l| {
                l.died
                    && l.creature
                    && l.controller == you
                    && (l.id == src || game.has_supertype(l.id, "LEGENDARY"))
            })
            .map(|l| l.id)
    });
    let Some(died_id) = died else {
        return false;
    };
    let died_obj = game.obj(died_id);
    let died_mv = died_obj.lki_def.as_ref().unwrap_or(&died_obj.def).mana_value();
    game.obj(id).def.mana_value() < died_mv
}
