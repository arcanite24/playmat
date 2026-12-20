//! Beamsplitter Mage: "Whenever you cast an instant or sorcery spell that targets only Beamsplitter Mage, if you control
//! one or more other creatures that spell could target, choose one of those creatures. Copy that spell. The copy
//! targets the chosen creature."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "BeamsplitterMage.BeamsplitterMageTriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new BeamsplitterMageEffect(), StaticFilters.FILTER_SPELL_AN_INSTANT_OR_SORCERY, false)",
        check,
    ),
    Handler::effect("BeamsplitterMage.BeamsplitterMageEffect", apply),
];

/// Whether every target of `spell` is `src` (and it has at least one target).
fn targets_only_source(spell: &StackItem, src: ObjId) -> bool {
    let mut saw_source = false;
    for group in &spell.targets {
        for t in group {
            if *t == Target::Obj(src) {
                saw_source = true;
            } else {
                return false;
            }
        }
    }
    saw_source
}

/// Whether `spell` could legally target `target`.
fn spell_can_target(game: &Game, spell: &StackItem, target: ObjId) -> bool {
    let def = game.item_def(spell);
    let defs = spell_target_defs(def, spell);
    defs.iter().any(|tdef| possible_targets(game, spell.controller, tdef, Some(spell.card)).1.contains(&target))
}

/// Other creatures controlled by `you` that `spell` could legally target (checking `src_zcc` as `checkNotSource`).
fn other_targetable_creatures(game: &Game, you: Seat, src: ObjId, src_zcc: u32, spell: &StackItem) -> Vec<ObjId> {
    game.battlefield
        .iter()
        .copied()
        .filter(|&p| {
            !game.obj(p).phased_out
                && game.obj(p).controller == you
                && game.has_type(p, CardType::Creature)
                && (p != src || game.obj(p).zcc != src_zcc)
                && spell_can_target(game, spell, p)
        })
        .collect()
}

/// `checkTrigger` + `checkInterveningIfClause`: spell targets only Beamsplitter Mage and you control at least one
/// other creature it could target.
fn check(game: &Game, item: &StackItem) -> bool {
    let Some(spell_id) = item.cast_spell else { return false };
    let Some(spell_item) =
        game.stack.iter().find(|i| i.card == spell_id && i.ability.is_none() && i.delayed.is_none())
    else {
        return false;
    };
    let src = item.card;
    if !targets_only_source(spell_item, src) {
        return false;
    }
    let src_zcc = item.ability.map(|(_, z)| z).unwrap_or_else(|| game.obj(src).zcc);
    !other_targetable_creatures(game, item.controller, src, src_zcc, spell_item).is_empty()
}

/// Chooses another creature you control that the triggering spell could target, copies that spell without prompting
/// for new targets, and retargets the copy to the chosen creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell_id) = cx.item.cast_spell else { return Some(()) };
    let Some(original) =
        game.stack.iter().find(|i| i.card == spell_id && i.ability.is_none() && i.delayed.is_none()).cloned()
    else {
        return Some(());
    };
    let (src, src_zcc) = cx.source;
    let possible = other_targetable_creatures(game, you, src, src_zcc, &original);
    if possible.is_empty() {
        return Some(());
    }
    let chosen = loop {
        match ask(game, d, you, &Query::Cards { objs: possible.clone(), required: true }) {
            Answer::Obj(o) if possible.contains(&o) => break o,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let chosen_zcc = game.obj(chosen).zcc;
    let copy = copy_spell_with(game, d, &original, you, false, false)?;
    if let Some(top) = Arc::make_mut(&mut game.stack).iter_mut().rev().find(|i| i.card == copy) {
        for (group, zccs) in top.targets.iter_mut().zip(top.target_zcc.iter_mut()) {
            for (t, z) in group.iter_mut().zip(zccs.iter_mut()) {
                if *t == Target::Obj(src) {
                    *t = Target::Obj(chosen);
                    *z = chosen_zcc;
                }
            }
        }
    }
    Some(())
}
