//! Gandalf, Goblins' Bane // Flameshape:
//! Adventure: "Look at the top two cards of your library and exile them face down. For as long as they remain
//! exiled, you may play them if you control a Wizard."

use super::*;

const PLAY: &str = "GandalfGoblinsBane.FlameshapePlayFromExileEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("GandalfGoblinsBane.FlameshapeEffect", apply),
    Handler::as_though("GandalfGoblinsBane.FlameshapePlayFromExileEffect", AsThough::Play(play)).lasting(),
];

/// Exiles the top two cards of your library face down and installs a lasting play-from-exile permission conditioned
/// on controlling a Wizard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top: Vec<ObjId> = game.player(you).library.iter().take(2).copied().collect();
    if top.is_empty() {
        return Some(());
    }
    let (src, zcc) = cx.source;
    let mut exiled = Vec::new();
    for c in top {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.obj_mut(c).exiled_face_down = true;
            game.exiled_for_source.push((src, zcc, c));
            exiled.push(c);
        }
    }
    if exiled.is_empty() {
        return Some(());
    }
    let static_eff: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": PLAY})).ok()?;
    let targets: Vec<Target> = exiled.into_iter().map(Target::Obj).collect();
    cx.run_on(game, d, &[static_eff], targets);
    Some(())
}

/// Allows playing the exiled cards (lands or spells) for as long as they remain exiled while you control a Wizard.
fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    let o = game.obj(id);
    if seat != cx.controller || o.zone != Zone::Exile {
        return None;
    }
    if !cx.targets.iter().any(|(t, zcc)| *t == Target::Obj(id) && *zcc == o.zcc) {
        return None;
    }
    if !controls_wizard(game, seat) {
        return None;
    }
    Some(PlayWay::default())
}

fn controls_wizard(game: &Game, seat: Seat) -> bool {
    game.battlefield.iter().any(|&o| {
        game.obj(o).controller == seat && game.has_type(o, CardType::Creature) && game.has_subtype(o, "Wizard")
    })
}
