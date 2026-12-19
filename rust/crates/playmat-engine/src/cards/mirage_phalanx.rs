//! Mirage Phalanx: "Soulbond. As long as Mirage Phalanx is paired with another creature, each of those creatures has
//! 'At the beginning of combat on your turn, create a token that's a copy of this creature, except it has haste and
//! loses soulbond. Exile it at end of combat.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MiragePhalanx.MiragePhalanxEffect", apply)];

/// Creates a token copy of this creature (or its last known information) with haste and without soulbond, and
/// schedules it to be exiled at end of combat.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let made = token_copy_modified(game, d, src, you, 1, &|def: &mut CardDef| {
        def.abilities.retain(|a| {
            !matches!(
                a,
                AbilityDef::TriggeredAbility { effects, .. }
                    if effects.iter().any(|e| matches!(
                        e,
                        EffectDef::SoulbondEntersSelfEffect | EffectDef::SoulbondEntersOtherEffect
                    ))
            )
        });
        def.abilities.push(AbilityDef::HasteAbility);
    });
    if d.stopped() {
        return None;
    }
    for t in made {
        if game.obj(t).zone != Zone::Battlefield {
            continue;
        }
        let delayed = Delayed {
            rule: "At end of combat, exile the token copies.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::ExileTargetEffect],
            source_zcc: cx.source.1,
            fixed: vec![(t, game.obj(t).zcc)],
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_end_of_combat.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    }
    Some(())
}
