//! Book Burning: "Any player may have Book Burning deal 6 damage to them. If no one does, target player mills six
//! cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BookBurning.BookBurningMillEffect", apply)];

/// Asks each living player in turn order starting with the controller whether to take 6 damage. If none does, the
/// target player mills six cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let source = cx.source_id();
    let source_name = game.obj(source).name().to_string();
    let message = format!("Have {source_name} deal 6 damage to you?");
    let order: Vec<Seat> = (0..game.seats())
        .map(|offset| (cx.controller() + offset) % game.seats())
        .filter(|s| !game.player(*s).lost)
        .collect();
    let mut mill = true;
    for seat in order {
        if choose_use(game, d, seat, &message)? {
            mill = false;
            deal_damage(game, source, Target::Player(seat), 6, false);
            if log::kept(game) {
                let line = format!("{} has {} deal 6 damage to them", log::player(seat), log::object(game, source));
                log::inform(game, line);
            }
        }
    }
    if mill {
        if let Some(target) = cx.player(0) {
            let top: Vec<ObjId> = game.player(target).library.iter().take(6).copied().collect();
            note(game, EventKind::Milled, Some(target), None, None, top.len() as i32);
            for c in top {
                game.move_to(c, Zone::Graveyard);
            }
        }
    }
    Some(())
}
