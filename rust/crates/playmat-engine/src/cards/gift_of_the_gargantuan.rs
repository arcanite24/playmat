//! Gift of the Gargantuan: "Look at the top four cards of your library. You may reveal a creature card and/or a land
//! card from among them and put the revealed cards into your hand. Put the rest on the bottom of your library in any
//! order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GiftOfTheGargantuan.GiftOfTheGargantuanEffect", apply)];

/// Looks at the top four cards of your library, optionally reveals and puts a creature and/or land card into your hand,
/// and puts the rest on the bottom of your library in any order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game.player(you).library.iter().take(4).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let chosen = super::in_the_presence_of_ages::choose_creature_and_or_land(game, d, you, &cards)?;
    if !chosen.is_empty() {
        let src = cx.source_id();
        let zcc = game.obj(src).zcc;
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc,
            paren: false,
            cards: chosen.iter().map(|c| (*c, Zone::Library)).collect(),
        });
        for &c in &chosen {
            game.move_to(c, Zone::Hand);
        }
    }
    let rest: Vec<ObjId> =
        cards.into_iter().filter(|c| !chosen.contains(c) && game.obj(*c).zone == Zone::Library).collect();
    if !rest.is_empty() && !put_on_library(game, d, you, &rest, false, true) {
        return None;
    }
    Some(())
}
