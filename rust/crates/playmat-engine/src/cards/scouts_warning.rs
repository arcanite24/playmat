//! Scout's Warning: "The next creature card you play this turn can be played as though it had flash. Draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::as_though("ScoutsWarning.ScoutsWarningAsThoughEffect", AsThough::Flash(flash))
        .on_start(save_creature_count),
];

fn save_creature_count(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let count = game.watch.spells.iter().filter(|s| s.caster == cx.controller && s.creature).count() as i32;
    cx.set_left(game, count);
    Some(Vec::new())
}

fn flash(game: &Game, cx: &StaticCx, seat: Seat, _id: ObjId, face: &CardDef) -> bool {
    if seat != cx.controller || !face.is(CardType::Creature) {
        return false;
    }
    let saved = cx.left(game, 0);
    let current = game.watch.spells.iter().filter(|s| s.caster == cx.controller && s.creature).count() as i32;
    current <= saved
}
