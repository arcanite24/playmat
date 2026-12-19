//! Mnemonic Nexus: "Each player shuffles their graveyard into their library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MnemonicNexus.MnemonicNexusEffect", apply)];

/// Each living player (starting with the controller, in turn order) moves their graveyard into their library and
/// shuffles it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        let gy: Vec<ObjId> = game.player(p).graveyard.clone();
        if gy.is_empty() {
            continue;
        }
        for c in gy {
            to_library(game, c, true);
        }
        let mut library = std::mem::take(&mut game.player_mut(p).library);
        game.rng.shuffle(&mut library);
        game.player_mut(p).library = library;
    }
    Some(())
}
