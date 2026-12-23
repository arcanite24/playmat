//! Megatron, Tyrant // Megatron, Destructive Force:
//! Front: "Your opponents can't cast spells during combat. At the beginning of your postcombat main phase, you may
//! convert Megatron. If you do, add {C} for each 1 life your opponents have lost this turn."
//! Back: "Whenever Megatron attacks, you may sacrifice another artifact. When you do, Megatron deals damage equal to
//! the sacrificed artifact's mana value to target creature. If excess damage would be dealt to that creature this
//! way, instead that damage is dealt to that creature's controller and you convert Megatron."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::rule(
        "MegatronTyrant.MegatronTyrantCantCastSpellsEffect",
        Rule::CantCast(opponents_during_combat),
    ),
    Handler::effect("MegatronTyrant.MegatronDestructiveForceEffect", destructive_force),
];

fn opponents_during_combat(game: &Game, cx: &StaticCx, seat: Seat, _id: ObjId, _face: &CardDef) -> bool {
    cx.opponent(seat)
        && matches!(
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

fn destructive_force(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let arts: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            p != src
                && !game.obj(p).phased_out
                && game.obj(p).controller == you
                && game.has_type(p, CardType::Artifact)
        })
        .collect();
    if arts.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &arts, &arts, 0, 1, "sacrifice another artifact")?;
    let Some(&art) = chosen.first() else { return Some(()) };
    if game.obj(art).zone != Zone::Battlefield {
        return Some(());
    }
    let mv = game.obj(art).def.mana_value() as i32;
    sacrifice(game, art);
    if mv < 1 {
        return Some(());
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            !game.obj(p).phased_out
                && game.has_type(p, CardType::Creature)
                && targetable(game, you, p, Some(src))
        })
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let target_pick = choose_cards(game, d, you, &creatures, &creatures, 1, 1, "target creature")?;
    let Some(&target) = target_pick.first() else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let target_ctrl = game.obj(target).controller;
    let toughness = game.power_toughness(target).1;
    let marked = game.obj(target).damage;
    let lethal = if game.has_ability(src, &AbilityDef::DeathtouchAbility) {
        1
    } else {
        (toughness - marked).max(0)
    };
    let excess = (mv - lethal).max(0);
    let to_creature = mv - excess;
    if to_creature > 0 {
        deal_damage(game, src, Target::Obj(target), to_creature, false);
    }
    if excess > 0 {
        deal_damage(game, src, Target::Player(target_ctrl), excess, false);
        if cx.source_on_battlefield(game) {
            transform(game, src);
        }
    }
    Some(())
}
