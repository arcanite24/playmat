//! Breaching Leviathan: "When Breaching Leviathan enters, if you cast it from your hand, tap all nonblue creatures.
//! Those creatures don't untap during their controllers' next untap steps."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BreachingLeviathan.BreachingLeviathanEffect", apply)];

/// Taps all nonblue creatures on the battlefield and prevents them from untapping during their controllers' next
/// untap steps.
fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.has_type(p, CardType::Creature) && !game.colors(p).contains(&Color::U))
        .collect();
    for p in targets {
        tap(game, p);
        let zcc = game.obj(p).zcc;
        if !game.skip_next_untap.contains(&(p, zcc)) {
            game.skip_next_untap.push((p, zcc));
        }
    }
    Some(())
}
