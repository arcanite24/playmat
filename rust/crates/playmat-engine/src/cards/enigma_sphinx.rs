//! Enigma Sphinx: "Flying. When Enigma Sphinx is put into your graveyard from the battlefield, put it into your
//! library third from the top. Cascade"

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "EnigmaSphinx.EnigmaSphinxTriggeredAbility",
        "new DiesSourceTriggeredAbility($0, false)",
        owned_by_controller,
    ),
    Handler::effect("EnigmaSphinx.EnigmaSphinxEffect", put_third_from_top),
];

fn owned_by_controller(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    game.obj(item.card).owner == item.controller
}

fn put_third_from_top(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let card = cx.source_id();
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let owner = game.obj(card).owner;
    // Move to library via move_to (puts on bottom), then reposition to 3rd from top (index 2).
    game.move_to(card, Zone::Library);
    if game.obj(card).zone == Zone::Library {
        let lib = &mut game.player_mut(owner).library;
        if let Some(pos) = lib.iter().position(|&id| id == card) {
            lib.remove(pos);
            let idx = 2.min(lib.len());
            lib.insert(idx, card);
        }
    }
    Some(())
}
