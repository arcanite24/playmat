//! Cathedral Membrane: "Defender. When Cathedral Membrane dies during combat, it deals 6 damage to each creature
//! it blocked this combat."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "CathedralMembrane.CathedralMembraneAbility",
        "new DiesSourceTriggeredAbility(new CathedralMembraneEffect())",
        during_combat,
    ),
    Handler::effect("CathedralMembrane.CathedralMembraneEffect", deal_six),
];

fn during_combat(game: &Game, _item: &StackItem) -> bool {
    matches!(
        game.step,
        Some(
            Step::BeginCombat
                | Step::DeclareAttackers
                | Step::DeclareBlockers
                | Step::FirstCombatDamage
                | Step::CombatDamage
                | Step::EndCombat
        )
    )
}

fn deal_six(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = (cx.source_id(), cx.item.ability.map_or(cx.source.1, |(_, z)| z));
    let mut targets: Vec<ObjId> = Vec::new();
    for &((blocker, bz), (attacker, az)) in &game.watch.blocks {
        if blocker == src
            && bz == zcc
            && game.obj(attacker).zone == Zone::Battlefield
            && game.obj(attacker).zcc == az
            && !targets.contains(&attacker)
        {
            targets.push(attacker);
        }
    }
    for t in targets {
        if game.obj(t).zone == Zone::Battlefield {
            deal_damage(game, src, Target::Obj(t), 6, false);
        }
    }
    Some(())
}
