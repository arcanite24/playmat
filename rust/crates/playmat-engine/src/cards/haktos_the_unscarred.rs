//! Haktos the Unscarred: "Haktos the Unscarred attacks each combat if able. As Haktos the Unscarred enters, choose 2,
//! 3, or 4 at random. Haktos the Unscarred has protection from each mana value other than the chosen number."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("HaktosTheUnscarred.HaktosTheUnscarredChooseEffect", apply),
    Handler::predicate("HaktosTheUnscarred.HaktosTheUnscarredPredicate", not_chosen_mv),
];

/// Chooses 2, 3, or 4 at random and records it on the entering permanent
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let id = cx.source_id();
    let number = 2 + game.rng.next_int_bound(3);
    let o = game.obj_mut(id);
    o.marks.retain(|m| !m.starts_with("haktos number "));
    o.marks.push(format!("haktos number {number}"));
    o.add_info("chosen number", &format!("Chosen number: {number}"));
    if log::kept(game) {
        let line = format!(
            "{}: {} has chosen {} at random",
            log::object(game, id),
            log::player(cx.controller()),
            number
        );
        log::inform(game, line);
    }
    Some(())
}

/// True when `id`'s mana value differs from the number chosen as `source` entered
fn not_chosen_mv(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(num) = source.and_then(|s| {
        game.obj(s).marks.iter().find_map(|m| m.strip_prefix("haktos number ")?.parse::<u32>().ok())
    }) else {
        return false;
    };
    let mv = if crate::state::ability_object() { 0 } else { game.obj(id).def.mana_value() };
    mv != num
}
