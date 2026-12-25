//! Megatron, Tyrant // Megatron, Destructive Force:
//! Front: "Your opponents can't cast spells during combat. At the beginning of your postcombat main phase, you may
//! convert Megatron. If you do, add {C} for each 1 life your opponents have lost this turn."
//! Back: "Whenever Megatron attacks, you may sacrifice another artifact. When you do, Megatron deals damage equal to
//! the sacrificed artifact's mana value to target creature. If excess damage would be dealt to that creature this
//! way, instead that damage is dealt to that creature's controller and you convert Megatron."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::rule("MegatronTyrant.MegatronTyrantCantCastSpellsEffect", Rule::CantCast(opponents_during_combat)),
    Handler::effect("MegatronTyrant.MegatronDestructiveForceEffect", destructive_force),
    Handler::effect("MegatronTyrant.MegatronDestructiveForceReflexiveEffect", reflexive_damage),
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
                && !cant_be_sacrificed(game, p)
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
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardEffect",
        "handler": "MegatronTyrant.MegatronDestructiveForceReflexiveEffect",
        "args": [mv.to_string()]
    }))
    .ok()?;
    let delayed = crate::state::Delayed {
        rule: "{this} deals damage equal to the sacrificed artifact's mana value to target creature. If excess damage would be dealt to that creature this way, instead that damage is dealt to that creature's controller and you convert {this}.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![TargetDef::TargetPermanent {
            filter: Filter::of(vec![Pred::Type { t: CardType::Creature }]),
            min: 1,
            max: 1,
            distribute: None,
            x_count: false,
            count: None,
        }],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}

fn reflexive_damage(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let amount = cx.arg_int(0)?;
    if amount < 1 {
        return Some(());
    }
    let target = cx.obj(0)?;
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let target_ctrl = game.obj(target).controller;
    let excess = super::damage_with_excess_effect::damage_with_excess(game, cx.source_id(), target, amount);
    if excess > 0 {
        deal_damage(game, cx.source_id(), Target::Player(target_ctrl), excess, false);
        if cx.source_on_battlefield(game) {
            transform(game, cx.source_id());
        }
    }
    Some(())
}
