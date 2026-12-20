//! Undead Sprinter: "Trample. Haste. You may cast this card from your graveyard if a non-Zombie creature died this turn.
//! If you do, this creature enters with a +1/+1 counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::as_though("UndeadSprinter.UndeadSprinterEffect", AsThough::PlayThen(play, cast)).in_any_zone(),
];

/// `CAST_FROM_NOT_OWN_HAND_ZONE`: this card, from its controller's graveyard, if a non-Zombie creature died this turn
/// (`UndeadSprinterCanCastWatcher`).
fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _: &CardDef) -> Option<PlayWay> {
    let non_zombie_died = game.watch.left_battlefield.iter().any(|l| {
        l.died
            && l.creature
            && !l.subtypes.iter().any(|t| t == "Zombie")
            && !game.obj(l.id).def.all_creature_types
    });
    (id == cx.source && seat == cx.controller && game.obj(id).zone == Zone::Graveyard && non_zombie_died)
        .then(PlayWay::default)
}

/// `UndeadSprinterAlternateCastWatcher`: a spell cast this way enters with a +1/+1 counter on it.
fn cast(game: &mut Game, d: &mut dyn Decider, _source: ObjId, controller: Seat, spell: ObjId) -> Option<()> {
    super::add_counter_entering_creature_effect::add_for_spell(game, d, controller, spell, "+1/+1 1")
}
