//! Precursor Golem: "Whenever a player casts an instant or sorcery spell that targets only a single Golem, that
//! player copies that spell for each other Golem that spell could target. Each copy targets a different one of those
//! Golems."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "PrecursorGolem.PrecursorGolemCopyTriggeredAbility",
        "new SpellCastAllTriggeredAbility(new PrecursorGolemCopySpellEffect(), StaticFilters.FILTER_SPELL_AN_INSTANT_OR_SORCERY, false, SetTargetPointer.SPELL)",
        targets_single_golem,
    ),
    Handler::effect("PrecursorGolem.PrecursorGolemCopySpellEffect", apply),
];

fn stack_item_for(game: &Game, id: ObjId) -> Option<&StackItem> {
    game.stack
        .iter()
        .find(|i| i.card == id && i.ability.is_none() && i.delayed.is_none())
}

fn single_golem_target(game: &Game, item: &StackItem) -> Option<ObjId> {
    let mut single: Option<ObjId> = None;
    for &t in item.targets.iter().flatten() {
        let Target::Obj(o) = t else {
            return None;
        };
        if game.obj(o).zone != Zone::Battlefield || !game.has_subtype(o, "Golem") {
            return None;
        }
        match single {
            None => single = Some(o),
            Some(prev) if prev == o => {}
            Some(_) => return None,
        }
    }
    single
}

fn targets_single_golem(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(spell_id) = item.cast_spell else {
        return false;
    };
    let Some(si) = stack_item_for(game, spell_id) else {
        return false;
    };
    single_golem_target(game, si).is_some()
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell_id) = cx.item.cast_spell else {
        return Some(());
    };
    let Some(original) = stack_item_for(game, spell_id).cloned() else {
        return Some(());
    };
    let Some(ignored_golem) = single_golem_target(game, &original) else {
        return Some(());
    };
    let def = game.obj(spell_id).def.clone();
    let target_defs = spell_target_defs(&def, &original);
    let Some(tdef) = target_defs.first() else {
        return Some(());
    };
    let (_, perms) = possible_targets_all(game, original.controller, tdef, Some(spell_id));
    let mut candidates: Vec<ObjId> = Vec::new();
    for p in perms {
        if p != ignored_golem && game.has_subtype(p, "Golem") && !candidates.contains(&p) {
            candidates.push(p);
        }
    }
    let slot_count = original.targets.len().max(1);
    for g in candidates {
        let Some(_copy_id) = copy_spell_with(game, d, &original, original.controller, false, false) else {
            if d.stopped() {
                return None;
            }
            continue;
        };
        let zcc = game.obj(g).zcc;
        if let Some(top) = Arc::make_mut(&mut game.stack).last_mut() {
            top.targets = vec![vec![Target::Obj(g)]; slot_count];
            top.target_zcc = vec![vec![zcc]; slot_count];
        }
    }
    Some(())
}
