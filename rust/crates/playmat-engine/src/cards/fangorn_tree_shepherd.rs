//! Fangorn, Tree Shepherd: "Treefolk you control have vigilance. Whenever one or more Treefolk you control attack,
//! add twice that much {G}. You don't lose unspent green mana as steps and phases end."

use super::*;
use crate::card::Mana;

pub const HANDLERS: &[Handler] = &[Handler::effect("FangornTreeShepherd.FangornTreeShepherdEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let amount = if cx.item.x > 0 {
        cx.item.x as u32
    } else {
        game.battlefield
            .iter()
            .filter(|&&id| {
                let o = game.obj(id);
                !o.phased_out && o.controller == you && o.attacking.is_some() && game.has_subtype(id, "Treefolk")
            })
            .count() as u32
    };
    if amount > 0 {
        let snow = game.is_snow(cx.source_id());
        game.player_mut(you).add_pool_mana(Mana::of(Color::G, amount * 2), snow, false);
    }
    Some(())
}
