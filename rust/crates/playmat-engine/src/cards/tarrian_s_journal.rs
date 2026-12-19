//! Tarrian's Journal // The Tomb of Aclazotz:
//! Back face: "{T}: You may cast a creature spell from your graveyard this turn. If you do, it enters with a finality
//! counter on it and is a Vampire in addition to its other types."

use super::*;

const PLAY_HANDLER: &str = "TarriansJournal.TheTombOfAclazotzEffect";

pub const HANDLERS: &[Handler] = &[Handler::as_though(
    "TarriansJournal.TheTombOfAclazotzEffect",
    AsThough::PlayThen(play, cast),
)];

/// `CAST_FROM_NOT_OWN_HAND_ZONE` until end of turn: allows casting one creature spell you own from your graveyard.
/// Tracks per-activation usage in `game.static_amounts` keyed by `(cx.source, cx.timestamp)`.
fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || cx.left(game, 0) != 0 {
        return None;
    }
    let o = game.obj(id);
    (o.owner == seat && o.zone == Zone::Graveyard && face.types.contains(&CardType::Creature))
        .then(PlayWay::default)
}

/// `TheTombOfAclazotzWatcher`: marks the first unused permission from this source as used, makes the creature enter
/// as a Vampire in addition to its other types, and adds a finality counter as it enters.
fn cast(game: &mut Game, d: &mut dyn Decider, source: ObjId, controller: Seat, spell: ObjId) -> Option<()> {
    // `cast_this_way` calls this once per matching static entry; guard so multiple activations in one turn only
    // consume one permission and apply one finality counter / Vampire grant per cast spell.
    let spell_zcc = game.obj(spell).zcc;
    let mark = format!("tomb_aclazotz_{}_{}", source.0, spell_zcc);
    if game.obj(spell).marks.contains(&mark) {
        return Some(());
    }
    game.obj_mut(spell).marks.push(mark);

    let key = game
        .card_statics
        .iter()
        .filter(|r| {
            r.source == source
                && r.controller == controller
                && matches!(
                    &r.effect,
                    EffectDef::CardStatic { handler, .. } if handler.java() == PLAY_HANDLER
                )
        })
        .map(|r| (r.source, r.timestamp))
        .find(|k| !game.static_amounts.iter().any(|(o, t, n)| (*o, *t) == *k && *n != 0));
    if let Some(key) = key {
        match game.static_amounts.iter_mut().find(|(o, t, _)| (*o, *t) == key) {
            Some(e) => e.2 = 1,
            None => game.static_amounts.push((key.0, key.1, 1)),
        }
    }
    game.subtypes_while_there.push((spell, spell_zcc + 1, "Vampire".into()));
    super::add_counter_entering_creature_effect::add_for_spell(game, d, controller, spell, "finality 1")
}
