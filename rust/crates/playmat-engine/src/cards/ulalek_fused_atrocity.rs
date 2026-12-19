//! Ulalek, Fused Atrocity: "Whenever you cast an Eldrazi spell, you may pay {C}{C}. If you do, copy all spells you
//! control, then copy all other activated and triggered abilities you control. You may choose new targets for the
//! copies."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UlalekFusedAtrocity.UlalekFusedAtrocityEffect", apply)];

/// Copies all spells the controller controls on the stack, then copies all other activated and triggered abilities
/// the controller controls on the stack, allowing new targets for each copy.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let spells: Vec<StackItem> = game
        .stack
        .iter()
        .filter(|i| i.controller == you && i.ability.is_none() && i.delayed.is_none())
        .cloned()
        .collect();
    for spell in spells {
        copy_spell_with(game, d, &spell, you, true, false)?;
    }
    let abilities: Vec<StackItem> = game
        .stack
        .iter()
        .filter(|i| i.controller == you && (i.ability.is_some() || i.delayed.is_some()))
        .cloned()
        .collect();
    for original in abilities {
        if let Some((i, _)) = original.ability {
            if matches!(
                game.item_def(&original).abilities.get(i),
                Some(AbilityDef::SimpleActivatedAbility { cant_be_copied: true, .. })
            ) {
                continue;
            }
        }
        let mut copy = original;
        copy.controller = you;
        copy.ward_of = None;
        Arc::make_mut(&mut game.stack).push(copy);
        let top = game.stack.len() - 1;
        if !choose_new_targets(game, d, top, you, false) {
            return None;
        }
    }
    Some(())
}
