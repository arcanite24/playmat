//! Hellcarver Demon: "Exile the top six cards of your library. You may cast any number of spells from among cards
//! exiled this way without paying their mana costs."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HellcarverDemon.HellcarverDemonEffect", apply)];

/// Exiles the top six cards of your library and lets you cast any number of nonland cards among them for free.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top: Vec<ObjId> = game.player(you).library.iter().take(6).copied().collect();
    for c in &top {
        game.move_to(*c, Zone::Exile);
    }
    let exiled: Vec<ObjId> = top.into_iter().filter(|c| game.obj(*c).zone == Zone::Exile).collect();
    super::etali_primal_storm::cast_multiple_for_free(game, d, cx, you, exiled)
}
