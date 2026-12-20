//! Jango Fett: "Menace, haste. Whenever Jango Fett attacks, put a bounty counter on target creature an opponent
//! controls. Whenever Jango Fett attacks, it gets +X/+0, where X is the number of creatures defending player controls
//! with a bounty counter on them."

use super::*;
use crate::card::Duration;

pub const HANDLERS: &[Handler] = &[Handler::effect("JangoFett.JangoFettEffect", apply)];

/// Counts creatures the defending player controls with a bounty counter on them and boosts the source by +X/+0 for as
/// long as it remains on the battlefield (`Duration.WhileOnBattlefield`).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let Some(defender) = cx.player(0).or(game.obj(src).attacking) else {
        return Some(());
    };
    let count = game
        .battlefield
        .iter()
        .filter(|&&p| {
            game.obj(p).controller == defender
                && game.has_type(p, CardType::Creature)
                && game.obj(p).counter("bounty") > 0
        })
        .count() as i32;
    if count > 0 {
        boost(game, src, count, 0, Duration::WhileOnBattlefield);
    }
    Some(())
}
