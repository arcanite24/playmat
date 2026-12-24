//! Greatbow Doyen: "Whenever an Archer you control deals damage to a creature, that Archer deals that much damage
//! to that creature's controller."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "GreatbowDoyen.GreatbowDoyenTriggeredAbility",
        "new DealtDamageAnyTriggeredAbility(new GreatbowDoyenEffect(), StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PLAYER, false)",
        archer_dealt_damage,
    ),
    Handler::effect("GreatbowDoyen.GreatbowDoyenEffect", deal_controller_damage),
];

fn is_archer_lki(game: &Game, id: ObjId, zcc: u32) -> bool {
    let o = game.obj(id);
    if o.zone == Zone::Battlefield && o.zcc == zcc {
        game.has_subtype(id, "Archer")
    } else {
        o.lki_def
            .as_ref()
            .unwrap_or(&o.def)
            .subtypes
            .iter()
            .any(|s| s == "Archer")
    }
}

fn target_creature_controller(game: &Game, to: Target, to_zcc: u32) -> Option<Seat> {
    let Target::Obj(c) = to else {
        return None;
    };
    let o = game.obj(c);
    if o.zone == Zone::Battlefield && o.zcc == to_zcc {
        game.has_type(c, CardType::Creature).then_some(o.controller)
    } else {
        game.watch
            .left_battlefield
            .iter()
            .rev()
            .find(|l| l.id == c && l.zcc == to_zcc)
            .filter(|l| l.creature)
            .map(|l| l.controller)
    }
}

fn archer_dealt_damage(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let Some(Target::Player(ctrl)) = item.targets.first().and_then(|g| g.first().copied()) else {
        return false;
    };
    let mut rem = item.x;
    for d in game.watch.damage.iter().rev() {
        if rem <= 0 {
            break;
        }
        if d.amount <= 0 {
            continue;
        }
        if target_creature_controller(game, d.to, d.to_zcc) == Some(ctrl) {
            rem -= d.amount;
            if d.source_controller == item.controller && is_archer_lki(game, d.source, d.source_zcc) {
                return true;
            }
        }
    }
    false
}

fn deal_controller_damage(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(ctrl) = cx.player(0) else {
        return Some(());
    };
    let you = cx.controller();
    let mut rem = cx.item.x;
    let mut hits: Vec<(ObjId, i32)> = Vec::new();
    for d in game.watch.damage.iter().rev() {
        if rem <= 0 {
            break;
        }
        if d.amount <= 0 {
            continue;
        }
        if target_creature_controller(game, d.to, d.to_zcc) == Some(ctrl) {
            rem -= d.amount;
            if d.source_controller == you && is_archer_lki(game, d.source, d.source_zcc) {
                hits.push((d.source, d.amount));
            }
        }
    }
    for (archer, amount) in hits.into_iter().rev() {
        deal_damage(game, archer, Target::Player(ctrl), amount, false);
    }
    Some(())
}
