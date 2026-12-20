//! Magus of the Mind: "{U}, {T}, Sacrifice Magus of the Mind: Shuffle your library, then exile the top X cards,
//! where X is one plus the number of spells cast this turn. Until end of turn, you may play cards exiled this way
//! without paying their mana costs."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MagusOfTheMind.MagusOfTheMindEffect", apply)];

/// Shuffles your library, exiles the top X cards (1 + total spells cast this turn), and lets you play them without
/// paying their mana costs until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let storm_count = game.players.iter().map(|p| p.spells_cast).sum::<u32>() as usize + 1;
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;

    let top: Vec<ObjId> = game.player(you).library.iter().take(storm_count).copied().collect();
    if top.is_empty() {
        return Some(());
    }
    let turn = game.turn;
    for c in top {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            let o = game.obj_mut(c);
            o.may_play = Some((you, turn));
            o.play_free = true;
            o.cast_only = false;
        }
    }
    Some(())
}
