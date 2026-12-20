//! Storm, Windrider: "Flying. Creatures with flying can't attack you or block creatures you control. Whenever you
//! cast a spell that targets one or more creatures, those creatures gain flying until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::restriction(
        "StormWindrider.StormWindriderEffect",
        applies,
        &[Restrict::CantAttack(no_attack), Restrict::CantBlock(no_block)],
    ),
    Handler::trigger(
        "StormWindrider.StormWindriderTriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new StormWindriderGainFlyingEffect(), StaticFilters.FILTER_SPELL_A, false, SetTargetPointer.SPELL)",
        check,
    ),
    Handler::effect("StormWindrider.StormWindriderGainFlyingEffect", gain_flying)
        .effects(&["new GainAbilityTargetEffect(FlyingAbility.getInstance())"]),
];

/// Creatures with flying (checked on the attacker for `CantAttack` and the blocker for `CantBlock`).
fn applies(game: &Game, _cx: &StaticCx, permanent: ObjId) -> bool {
    game.has_type(permanent, CardType::Creature) && game.has_ability(permanent, &AbilityDef::FlyingAbility)
}

/// In a duel, every defender an opponent's creature can attack is you or a planeswalker you control.
fn no_attack(game: &Game, cx: &StaticCx, attacker: ObjId) -> bool {
    cx.opponent(game.obj(attacker).controller)
}

/// Creatures with flying can't block creatures you control.
fn no_block(game: &Game, cx: &StaticCx, _blocker: ObjId, attacker: ObjId) -> bool {
    game.obj(attacker).controller == cx.controller
}

/// Deduplicated creatures on the battlefield targeted by `spell`, in target order.
fn targeted_creatures(game: &Game, spell: ObjId) -> Vec<ObjId> {
    let mut out = Vec::new();
    let Some(item) = game.stack.iter().rev().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
    else {
        return out;
    };
    for target in item.targets.iter().flatten() {
        if let Target::Obj(o) = *target {
            if game.obj(o).zone == Zone::Battlefield && game.has_type(o, CardType::Creature) && !out.contains(&o) {
                out.push(o);
            }
        }
    }
    out
}

/// Triggers when the spell you cast targets one or more creatures on the battlefield.
/// Java checks this only as it triggers, so it still holds as it resolves.
fn check(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let Some(spell) = t.cast_spell else { return false };
    !targeted_creatures(game, spell).is_empty()
}

/// Grants flying until end of turn to the creatures targeted by the triggering spell.
fn gain_flying(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.item.cast_spell else { return Some(()) };
    let targets: Vec<Target> = targeted_creatures(game, spell).into_iter().map(Target::Obj).collect();
    if !targets.is_empty() {
        cx.run_on(game, d, cx.effects, targets);
    }
    Some(())
}
