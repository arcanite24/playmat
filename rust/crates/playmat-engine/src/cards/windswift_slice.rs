//! Windswift Slice: "Target creature you control deals damage equal to its power to target creature you don't control.
//! Create a number of 1/1 green Elf Warrior creature tokens equal to the amount of excess damage dealt this way."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("WindswiftSlice.WindswiftSliceEffect", apply).tokens(&["ElfWarriorToken"])];

/// Has the first target creature deal damage equal to its power to the second target creature, then creates 1/1 green
/// Elf Warrior tokens equal to any excess damage dealt.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (Some(attacker), Some(defender)) = (cx.obj(0), cx.obj(1)) else {
        return Some(());
    };
    if game.obj(attacker).zone != Zone::Battlefield || game.obj(defender).zone != Zone::Battlefield {
        return Some(());
    }
    let power = game.power_toughness(attacker).0;
    if power < 1 {
        return Some(());
    }
    let before = game.watch.damage.len();
    deal_damage(game, attacker, Target::Obj(defender), power, false);
    let excess: i32 = game.watch.damage[before..]
        .iter()
        .filter(|s| s.to == Target::Obj(defender) && s.excess > 0)
        .map(|s| s.excess)
        .sum();
    if excess > 0 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, excess);
        }
    }
    Some(())
}
