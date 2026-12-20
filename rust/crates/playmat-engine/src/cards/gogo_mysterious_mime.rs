//! Gogo, Mysterious Mime: "At the beginning of combat on your turn, you may have Gogo become a copy of another target
//! creature you control until end of turn, except its name is Gogo, Mysterious Mime. If you do, Gogo and that
//! creature each get +2/+0 and gain haste until end of turn and attack this turn if able."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GogoMysteriousMime.GogoMysteriousMimeEffect", apply)];

/// Copies target creature until end of turn with the name Gogo, Mysterious Mime, then gives both +2/+0, haste, and
/// attacks this turn if able.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if !cx.source_on_battlefield(game) || game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let mut copy = (*game.obj(target).copiable()).clone();
    copy.name = "Gogo, Mysterious Mime".into();
    become_copy_until_end_of_turn(game, src, Arc::new(copy));
    let effects = [
        EffectDef::BoostTargetEffect {
            power: crate::card::Amount::Fixed(2),
            toughness: crate::card::Amount::Fixed(0),
            duration: crate::card::Duration::EndOfTurn,
        },
        EffectDef::GainAbilityTargetEffect {
            ability: Box::new(AbilityDef::HasteAbility),
            duration: crate::card::Duration::EndOfTurn,
        },
        EffectDef::AttacksIfAbleTargetEffect { end_of_combat: false },
    ];
    cx.run_on(game, d, &effects, vec![Target::Obj(src), Target::Obj(target)]);
    Some(())
}
