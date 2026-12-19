//! Cyclone: "At the beginning of your upkeep, put a wind counter on Cyclone, then sacrifice Cyclone unless you pay
//! {G} for each wind counter on it. If you pay, Cyclone deals damage equal to the number of wind counters on it to
//! each creature and each player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Cyclone.CycloneEffect", apply)];

/// Offers to pay {G} for each wind counter on Cyclone. If paid, deals that much damage to each creature and each
/// player; otherwise sacrifices Cyclone.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let total = game.obj(src).counter("wind").max(0);
    // Matches upstream XMage Cyclone.java lines 74 & 83-86 + ManaCostImpl.java:261: `ManaCostImpl.canPay` always
    // returns `true` and `choice()` never calls `pay()`, so Java always asks `chooseUse` and if yes deals damage
    // without paying any mana.
    let paid = if total == 0 { true } else { choose_use(game, d, you, "Pay Cyclone's Upkeep?")? };
    if paid {
        if total > 0 {
            let creatures: Vec<ObjId> = game
                .battlefield
                .iter()
                .copied()
                .filter(|&o| game.has_type(o, CardType::Creature))
                .collect();
            for c in creatures {
                deal_damage(game, src, Target::Obj(c), total, false);
            }
            for p in 0..game.seats() {
                if !game.player(p).lost {
                    deal_damage(game, src, Target::Player(p), total, false);
                }
            }
        }
    } else if cx.source_on_battlefield(game) {
        sacrifice(game, src);
    }
    Some(())
}
