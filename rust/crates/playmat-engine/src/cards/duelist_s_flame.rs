//! Duelist's Flame: "Until end of turn, target blocked creature you control gets +X/+0 and gains trample and
//! 'Whenever this creature deals combat damage to a player, look at that many cards from the top of your library.
//! Exile up to one nonland card from among them and put the rest on the bottom of your library in a random order.
//! You may cast the exiled card without paying its mana cost.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DuelistsFlame.DuelistsFlameEffect", apply)];

/// Looks at the top X cards (X is the combat damage dealt), exiles up to one nonland card among them, puts the rest
/// on the bottom in a random order, and allows casting the exiled card without paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let damage = cx.item.x;
    if damage < 1 {
        return Some(());
    }
    let top: Vec<ObjId> = game.player(you).library.iter().take(damage as usize).copied().collect();
    if top.is_empty() {
        return Some(());
    }
    let nonland: Vec<ObjId> = top.iter().copied().filter(|&c| !game.has_type(c, CardType::Land)).collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &top, &nonland, 0, 1, &rule)?.first().copied();
    if let Some(c) = chosen {
        game.move_to(c, Zone::Exile);
    }
    let rest: Vec<ObjId> = top.into_iter().filter(|&c| game.obj(c).zone == Zone::Library).collect();
    if !put_on_library(game, d, you, &rest, false, false) {
        return None;
    }
    if let Some(c) = chosen.filter(|&c| game.obj(c).zone == Zone::Exile) {
        super::breaching_dragonstorm::cast_for_free(game, d, you, c, |_, _| true)?;
    }
    Some(())
}
