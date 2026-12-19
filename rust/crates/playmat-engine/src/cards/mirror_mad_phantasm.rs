//! Mirror-Mad Phantasm: "{1}{U}: Mirror-Mad Phantasm's owner shuffles it into their library. If that player does,
//! they reveal cards from the top of that library until a card named Mirror-Mad Phantasm is revealed. That player puts
//! that card onto the battlefield and all other cards revealed this way into their graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MirrorMadPhantasm.MirrorMadPhantasmEffect", apply)];

/// Shuffles Mirror-Mad Phantasm into its owner's library, reveals cards until a card named Mirror-Mad Phantasm is
/// found, puts that card onto the battlefield under its owner's control, and mills the rest.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let owner = game.obj(src).owner;
    to_library(game, src, true);
    let mut library = std::mem::take(&mut game.player_mut(owner).library);
    game.rng.shuffle(&mut library);
    game.player_mut(owner).library = library;

    let mut revealed = Vec::new();
    let mut found = None;
    for &c in &game.player(owner).library {
        revealed.push(c);
        if game.obj(c).def.name == "Mirror-Mad Phantasm" {
            found = Some(c);
            break;
        }
    }
    if !revealed.is_empty() {
        let cards = revealed.iter().map(|&c| (c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc: cx.source.1,
            paren: false,
            cards,
        });
    }
    if let Some(card) = found {
        enter_battlefield(game, d, card, owner, false);
        if d.stopped() {
            return None;
        }
        revealed.retain(|&c| c != card);
    }
    for c in revealed {
        game.move_to(c, Zone::Graveyard);
    }
    Some(())
}
