//! Angel's Trumpet: "All creatures have vigilance. At the beginning of each player's end step, tap all untapped
//! creatures that player controls that didn't attack this turn. Angel's Trumpet deals damage to the player equal to
//! the number of creatures tapped this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AngelsTrumpet.AngelsTrumpetTapEffect", apply)];

/// Taps all untapped creatures the active player controls that didn't attack this turn, then deals that much damage
/// to that player from this permanent.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = game.active else { return Some(()) };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.controller == player
                && game.has_type(id, CardType::Creature)
                && !o.tapped
                && !game.attacked_this_turn.contains(&(id, o.zcc))
        })
        .collect();
    let mut count = 0i32;
    for id in creatures {
        if !game.obj(id).tapped {
            tap(game, id);
            count += 1;
        }
    }
    if count > 0 {
        deal_damage(game, cx.source_id(), Target::Player(player), count, false);
    }
    Some(())
}
