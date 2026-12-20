//! Haphazard Bombardment: "When Haphazard Bombardment enters the battlefield, choose four nonenchantment permanents
//! you don't control and put an aim counter on each of them. At the beginning of your end step, if two or more
//! permanents you don't control have an aim counter on them, destroy one of those permanents at random."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("HaphazardBombardment.HaphazardBombardmentEffect", apply),
    Handler::effect("HaphazardBombardment.HaphazardBombardmentEndOfTurnEffect", end_of_turn),
];

/// Chooses four nonenchantment permanents you don't control (or all of them if four or fewer) and puts an aim
/// counter on each
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut permanents: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| game.obj(*o).controller != you && !game.has_type(*o, CardType::Enchantment))
        .collect();
    if permanents.len() > 4 {
        permanents = choose_cards(game, d, you, &permanents, &permanents, 4, 4, "nonenchantment permanents")?;
    }
    for p in permanents {
        add_counters_by(game, p, "aim", 1, Some(you));
    }
    Some(())
}

/// Destroys a random non-indestructible permanent you don't control with an aim counter on it
fn end_of_turn(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let pool: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| {
            game.obj(*o).controller != you
                && game.obj(*o).counter("aim") > 0
                && !game.has_ability(*o, &AbilityDef::IndestructibleAbility)
        })
        .collect();
    if pool.is_empty() {
        return Some(());
    }
    let i = if pool.len() < 2 { 0 } else { game.rng.next_int_bound(pool.len() as i32) as usize };
    destroy(game, pool[i]);
    Some(())
}
