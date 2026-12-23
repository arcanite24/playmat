//! Umbris, Fear Manifest: "Umbris, Fear Manifest gets +1/+1 for each card your opponents own in exile. Whenever
//! Umbris or another Nightmare or Horror you control enters, target opponent exiles cards from the top of their
//! library until they exile a land card."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::value("UmbrisFearManifest.UmbrisFearManifestValue", opponents_exiled),
    Handler::effect("UmbrisFearManifest.UmbrisFearManifestEffect", apply),
];

fn opponents_exiled(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.exile.iter().filter(|&&c| game.obj(c).owner != you).count() as i32
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    while let Some(&top) = game.player(opp).library.first() {
        game.move_to(top, Zone::Exile);
        if game.has_type(top, CardType::Land) {
            break;
        }
    }
    Some(())
}
