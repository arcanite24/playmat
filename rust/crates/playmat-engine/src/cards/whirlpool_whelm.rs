//! Whirlpool Whelm: "Clash with an opponent, then return target creature to its owner's hand. If you win, you may put
//! that creature on top of its owner's library instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WhirlpoolWhelm.WhirlpoolWhelmEffect", apply)];

/// Clashes with an opponent, then returns target creature to its owner's hand, or to the top of its owner's library
/// if the controller won the clash and chooses to do so.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creature = cx.obj(0);
    let (won, _) = do_clash(game, d, you, cx.source)?;
    let Some(c) = creature else { return Some(()) };
    if game.obj(c).zone != Zone::Battlefield {
        return Some(());
    }
    let top_of_library = if won {
        let name = game.obj(c).name().to_string();
        choose_use(game, d, you, &format!("Put {name} to top of its owner's library instead?"))?
    } else {
        false
    };
    if top_of_library {
        to_library(game, c, true);
    } else {
        game.move_to(c, Zone::Hand);
    }
    Some(())
}
