//! Scalpelexis: "Flying. Whenever Scalpelexis deals combat damage to a player, that player exiles the top four cards
//! of their library. If two or more of those cards have the same name, repeat this process."

use super::*;
use std::collections::HashSet;

pub const HANDLERS: &[Handler] = &[Handler::effect("Scalpelexis.ScalpelexisEffect", apply)];

/// Exiles the top four cards of the target player's library, repeating while any two cards in the batch share a name.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    let mut names = HashSet::new();
    loop {
        let top: Vec<ObjId> = game.player(player).library.iter().take(4).copied().collect();
        names.clear();
        let mut repeat = false;
        for &c in &top {
            let name = game.obj(c).name().to_string();
            if !names.insert(name) {
                repeat = true;
                break;
            }
        }
        for c in top {
            game.move_to(c, Zone::Exile);
        }
        if !repeat {
            break;
        }
    }
    Some(())
}
