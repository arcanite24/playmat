//! Silent-Blade Oni: "Whenever Silent-Blade Oni deals combat damage to a player, look at that player's hand. You may
//! cast a spell from among those cards without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SilentBladeOni.SilentBladeOniEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let hand = game.player(opp).hand.clone();
    if !hand.is_empty() {
        let names: Vec<String> = hand.iter().map(|&c| log::object(game, c)).collect();
        log::inform(game, format!("{} looks at {}'s hand: {}", log::player(you), log::player(opp), names.join(", ")));
    }
    // `cast_one_for_free_from` excludes lands automatically, matching `FILTER_CARD_NON_LAND`.
    cast_one_for_free_from(game, d, you, cx.source_id(), &Filter::default(), &hand).then_some(())
}
