//! Mythos of Vadrok: "Mythos of Vadrok deals 5 damage divided as you choose among any number of target creatures
//! and/or planeswalkers. If {W}{U} was spent to cast this spell, until your next turn, those permanents can't attack or
//! block and their activated abilities can't be activated."

use super::*;

const CANT_ATTACK_OR_BLOCK: &str = "MythosOfVadrok.MythosOfVadrokRestrictionEffect";
const CANT_ACTIVATE: &str = "MythosOfVadrok.MythosOfVadrokAbilityLockEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MythosOfVadrok.MythosOfVadrokEffect", apply),
    Handler::restriction(
        "MythosOfVadrok.MythosOfVadrokRestrictionEffect",
        is_targeted,
        &[Restrict::CantAttack(never_attack), Restrict::CantBlock(never_block)],
    )
    .until_your_next_turn(),
    Handler::rule(
        "MythosOfVadrok.MythosOfVadrokAbilityLockEffect",
        Rule::CantUseActivatedAbilities(is_targeted),
    )
    .until_your_next_turn(),
];

/// Adds both the attack/block restriction and the activated-ability lock (including mana abilities) to all legal
/// targets of the spell until its controller's next turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let targets: Vec<Target> = cx.objs(0).into_iter().map(Target::Obj).collect();
    if targets.is_empty() {
        return Some(());
    }
    let mut effects = Vec::with_capacity(2);
    for name in [CANT_ATTACK_OR_BLOCK, CANT_ACTIVATE] {
        let handler = serde_json::from_value(serde_json::json!(name)).ok()?;
        effects.push(EffectDef::CardStatic {
            handler,
            args: Vec::new(),
            effects: Vec::new(),
            filters: Vec::new(),
            abilities: Vec::new(),
        });
    }
    cx.run_on(game, d, &effects, targets);
    Some(())
}

/// Matches any permanent still corresponding to one of the spell's targets.
fn is_targeted(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.targets.iter().any(|(t, zcc)| matches!(t, Target::Obj(o) if *o == id && game.obj(*o).zcc == *zcc))
}

fn never_attack(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}

fn never_block(_game: &Game, _cx: &StaticCx, _blocker: ObjId, _attacker: ObjId) -> bool {
    true
}
