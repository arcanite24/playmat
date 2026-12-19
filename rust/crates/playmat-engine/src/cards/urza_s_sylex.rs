//! Urza's Sylex: "{2}{W}{W}, {T}, Exile Urza's Sylex: Each player chooses six lands they control. Destroy all other
//! permanents. Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UrzasSylex.UrzasSylexEffect", apply)];

/// In turn order from the controller, each player with more than six lands chooses six lands they control (those with
/// six or fewer keep all of them). Then every other active permanent on the battlefield is destroyed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let order: Vec<Seat> = (0..game.seats()).map(|k| (you + k) % game.seats()).filter(|p| !game.player(*p).lost).collect();
    let mut to_keep: Vec<ObjId> = Vec::new();
    for p in order {
        let lands: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| !game.obj(id).phased_out && game.obj(id).controller == p && game.has_type(id, CardType::Land))
            .collect();
        if lands.len() <= 6 {
            to_keep.extend(lands);
            continue;
        }
        let chosen = choose_cards_rounds(game, d, p, &lands, 6, 6)?;
        to_keep.extend(chosen);
    }
    let all: Vec<ObjId> = game.battlefield.iter().copied().filter(|&id| !game.obj(id).phased_out).collect();
    for id in all {
        if !to_keep.contains(&id) {
            destroy(game, id);
        }
    }
    Some(())
}
