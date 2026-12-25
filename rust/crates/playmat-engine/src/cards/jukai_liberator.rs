//! `JukaiLiberator.JukaiLiberatorEffect`:
//! "Whenever Jukai Liberator deals combat damage to a player, choose land or nonland. Seek a permanent card of the chosen type."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("JukaiLiberator.JukaiLiberatorEffect", apply).filters(&[
        "StaticFilters.FILTER_CARD_LAND",
        "StaticFilters.FILTER_CARD_NON_LAND_PERMANENT",
    ]),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let land = choose_use(game, d, you, "Choose land or nonland (Yes = Land, No = Nonland)")?;
    let filter = if land { &cx.filters[0] } else { &cx.filters[1] };
    let matches: Vec<ObjId> = game
        .player(you)
        .library
        .iter()
        .copied()
        .filter(|&id| game.filter_matches(filter, you, Some(cx.source_id()), id))
        .collect();
    if matches.is_empty() {
        return Some(());
    }
    let idx = if matches.len() > 1 { game.rng.next_int_bound(matches.len() as i32) as usize } else { 0 };
    let card = matches[idx];
    game.move_to(card, Zone::Hand);
    Some(())
}
