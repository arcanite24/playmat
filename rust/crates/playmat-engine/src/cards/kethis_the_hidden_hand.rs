//! Kethis, the Hidden Hand: "Exile two legendary cards from your graveyard: Until end of turn, each legendary
//! card in your graveyard gains 'You may play this card from your graveyard.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::as_though(
    "KethisTheHiddenHand.KethisTheHiddenHandEffect",
    AsThough::Play(play),
)
.on_start(snapshot)];

fn snapshot(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let out = game
        .player(cx.controller)
        .graveyard
        .iter()
        .copied()
        .filter(|&id| game.obj(id).def.supertypes.iter().any(|s| s.eq_ignore_ascii_case("LEGENDARY")))
        .map(|id| (Target::Obj(id), game.obj(id).zcc))
        .collect();
    Some(out)
}

fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Graveyard {
        return None;
    }
    let zcc = game.obj(id).zcc;
    if cx.targets.iter().any(|(t, z)| *t == Target::Obj(id) && *z == zcc) {
        Some(PlayWay::default())
    } else {
        None
    }
}
