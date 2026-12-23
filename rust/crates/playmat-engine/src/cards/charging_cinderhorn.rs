//! Charging Cinderhorn: "Haste. At the beginning of each player's end step, if no creatures attacked this turn,
//! put a fury counter on Charging Cinderhorn. Then Charging Cinderhorn deals damage equal to the number of fury
//! counters on it to that player."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ChargingCinderhorn.ChargingCinderhornDamageTargetEffect", apply),
    Handler::condition("ChargingCinderhorn.ChargingCinderhornCondition", no_creatures_attacked),
];

/// True when no player declared an attacker this turn (`AttackedThisTurnWatcher`).
fn no_creatures_attacked(game: &Game, _you: Seat, _src: ObjId) -> bool {
    game.players.iter().all(|p| !p.attacked)
}

/// Adds a fury counter if still on the battlefield, then deals damage equal to the fury counter count (using LKI
/// counters if it already left the battlefield) to the targeted player.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let count = if cx.source_on_battlefield(game) {
        add_counters_by(game, src, "fury", 1, Some(cx.controller()));
        game.obj(src).counter("fury")
    } else {
        game.obj(src)
            .lki_counters
            .iter()
            .find(|(k, _)| k == "fury")
            .map_or(0, |(_, v)| *v)
    };
    if let Some(p) = cx.player(0) {
        if !game.player(p).lost && count > 0 {
            deal_damage(game, src, Target::Player(p), count, false);
        }
    }
    Some(())
}
