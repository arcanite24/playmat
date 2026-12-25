//! Hordewing Skaab: "Whenever one or more Zombies you control deal combat damage to one or more of your opponents,
//! you may draw cards equal to the number of opponents dealt damage this way. If you do, discard that many cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "HordewingSkaab.HordewingSkaabTriggeredAbility",
    "new OneOrMoreCombatDamagePlayerTriggeredAbility(new HordewingSkaabEffect(), StaticFilters.FILTER_CONTROLLED_CREATURES)",
    zombie_dealt_combat_damage,
),
Handler::effect("HordewingSkaab.HordewingSkaabEffect", apply)];

fn damaged_opponents(game: &Game, you: Seat) -> usize {
    let mut opps: Vec<Seat> = Vec::new();
    for d in &game.watch.damage {
        if !d.combat || d.source_controller != you {
            continue;
        }
        let Target::Player(p) = d.to else { continue };
        if p == you || opps.contains(&p) {
            continue;
        }
        let src = game.obj(d.source);
        let is_zombie = (src.zone == Zone::Battlefield && src.zcc == d.source_zcc && game.has_subtype(d.source, "Zombie"))
            || src.lki_def.as_ref().is_some_and(|l| l.subtypes.iter().any(|s| s == "Zombie"))
            || src.def.subtypes.iter().any(|s| s == "Zombie");
        if is_zombie {
            opps.push(p);
        }
    }
    opps.len()
}

fn zombie_dealt_combat_damage(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    damaged_opponents(game, item.controller) > 0
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = damaged_opponents(game, you) as i32;
    if n <= 0 {
        return Some(());
    }
    let e = EffectDef::DrawDiscardControllerEffect {
        draw: n,
        discard: n,
        optional: true,
    };
    cx.run(game, d, &[e]);
    Some(())
}
