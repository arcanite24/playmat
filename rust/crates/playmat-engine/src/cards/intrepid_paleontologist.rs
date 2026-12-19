//! Intrepid Paleontologist: "{T}: Add one mana of any color. {2}: Exile target card from a graveyard. You may cast
//! Dinosaur creature spells from among cards you own exiled with Intrepid Paleontologist. If you cast a spell this
//! way, that creature enters with a finality counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::as_though(
    "IntrepidPaleontologist.IntrepidPaleontologistPlayEffect",
    AsThough::PlayThen(play, cast),
)];

/// Allows its controller to cast Dinosaur creature cards they own exiled with this permanent.
fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller {
        return None;
    }
    let o = game.obj(id);
    if o.owner != seat || o.zone != Zone::Exile {
        return None;
    }
    let is_dinosaur =
        face.has_subtype("Dinosaur") || face.abilities.iter().any(|a| matches!(a, AbilityDef::ChangelingAbility));
    if !face.types.contains(&CardType::Creature) || !is_dinosaur {
        return None;
    }
    let src_zcc = game.obj(cx.source).zcc;
    let exiled_here = game.exiled_for_source.iter().any(|(s, z, c)| *s == cx.source && *z == src_zcc && *c == id);
    exiled_here.then(PlayWay::default)
}

/// `IntrepidPaleontologistWatcher`: a creature spell cast this way enters with a finality counter on it.
fn cast(game: &mut Game, d: &mut dyn Decider, _source: ObjId, controller: Seat, spell: ObjId) -> Option<()> {
    super::add_counter_entering_creature_effect::add_for_spell(game, d, controller, spell, "finality 1")
}
