//! Eye of the Storm: "Whenever a player casts an instant or sorcery card, exile it. Then that player copies each
//! instant or sorcery card exiled with Eye of the Storm. For each copy, the player may cast the copy without paying
//! its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "EyeOfTheStorm.EyeOfTheStormAbility",
        "new SpellCastAllTriggeredAbility(new EyeOfTheStormEffect1(), StaticFilters.FILTER_SPELL_AN_INSTANT_OR_SORCERY, false, SetTargetPointer.SPELL)",
        is_card_spell,
    ),
    Handler::effect("EyeOfTheStorm.EyeOfTheStormEffect1", apply),
];

fn is_card_spell(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(Target::Obj(spell)) = item.targets.iter().flatten().find_map(|t| match *t {
        Target::Obj(o) => Some(Target::Obj(o)),
        Target::Player(_) => None,
    }) else {
        return false;
    };
    !game.obj(spell).token
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else {
        return Some(());
    };
    let spell_controller = game
        .stack
        .iter()
        .find(|i| i.card == spell && i.ability.is_none())
        .map(|i| i.controller)
        .unwrap_or_else(|| game.obj(spell).controller);
    if !game.obj(spell).token {
        if game.obj(spell).zone == Zone::Stack {
            game.move_to(spell, Zone::Exile);
        }
        // In `EyeOfTheStorm.java:118,125`, an MDFC spell's `spell.getCard()` is a `ModalDoubleFacedCardHalf` whose
        // half UUID is not in `gameCards`, so `game.getCard(uuid)` returns null and it is never added to `copiedCards`.
        let is_mdfc = game.obj(spell).def.back.is_some();
        if game.obj(spell).zone == Zone::Exile && !is_mdfc {
            game.obj_mut(spell).exiled_with = Some(cx.source);
            if !game.exiled_for_source.contains(&(cx.source.0, cx.source.1, spell)) {
                game.exiled_for_source.push((cx.source.0, cx.source.1, spell));
            }
        }
    }
    let mut remaining: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&id| {
            game.obj(id).exiled_with == Some(cx.source)
                || game.exiled_for_source.contains(&(cx.source.0, cx.source.1, id))
        })
        .collect();
    // Matches `EyeOfTheStorm.java`: prompt to continue casting when 2+ cards remain, copy into exile (leaving uncast
    // copies in exile via `GameState.copyCard`), then prompt to cast each copy directly without `MayCastTargetCardEffect`.
    let mut continue_casting = true;
    while !remaining.is_empty() && continue_casting {
        continue_casting = remaining.len() > 1
            && choose_use(game, d, spell_controller, "Cast one of the copied cards without paying its mana cost?")?;
        let card = if remaining.len() == 1 {
            remaining.remove(0)
        } else {
            let chosen = choose_cards(game, d, spell_controller, &remaining, &remaining, 1, 1, "card to copy")?;
            let Some(&c) = chosen.first() else {
                break;
            };
            remaining.retain(|&x| x != c);
            c
        };
        let def = game.obj(card).def.clone();
        let copy_id = game.create_obj(def, cx.controller(), Zone::Exile);
        Arc::make_mut(&mut game.exile).push(copy_id);
        let copy_name = game.obj(copy_id).def.name.clone();
        if choose_use(game, d, spell_controller, &format!("Cast {copy_name} without paying mana cost?"))? {
            let cast = cast_allowed_with(game, d, spell_controller, copy_id, true);
            if d.stopped() {
                return None;
            }
            if cast {
                game.obj_mut(copy_id).token = true;
            }
        }
    }
    Some(())
}
