//! Spellbinder: "Imprint - When Spellbinder enters, you may exile an instant card from your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Spellbinder.SpellbinderImprintEffect", apply),
    Handler::trigger(
        "Spellbinder.SpellbinderTriggeredAbility",
        "new DealsDamageToAPlayerAllTriggeredAbility(new SpellbinderCopyEffect(), StaticFilters.FILTER_PERMANENT_CREATURE, true, SetTargetPointer.NONE, true)",
        equipped_dealt_combat_damage,
    ),
    Handler::effect("Spellbinder.SpellbinderCopyEffect", copy_and_cast),
];

fn equipped_dealt_combat_damage(game: &Game, item: &StackItem) -> bool {
    let Some((attacker, _)) = item.combat_damager else { return false };
    game.attached(item.card) == Some(attacker)
}

fn copy_and_cast(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let src_zcc = game.obj(src).zcc;
    let Some(imprinted) = game
        .exile
        .iter()
        .copied()
        .find(|&c| game.obj(c).zone == Zone::Exile && game.obj(c).exiled_with == Some((src, src_zcc)))
    else {
        return Some(());
    };
    let name = game.obj(imprinted).name().to_string();
    if !choose_use(game, d, you, &format!("Create a copy of {name}?"))? {
        return Some(());
    }
    let def = game.obj(imprinted).def.clone();
    let copy = game.create_obj(def, you, Zone::Exile);
    Arc::make_mut(&mut game.exile).push(copy);
    game.obj_mut(copy).token = true;
    if choose_use(game, d, you, "Cast the copied card without paying mana cost?")? {
        cast_free_face(game, d, you, copy);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    let instants: Vec<ObjId> = hand.iter().copied().filter(|c| game.has_type(*c, CardType::Instant)).collect();
    if hand.is_empty() || instants.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &hand, &instants, 1, 1, &rule)?;
    if let Some(&c) = chosen.first() {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.obj_mut(c).exiled_with = Some(cx.source);
        }
        if cx.source_on_battlefield(game) {
            let text = format!("[Imprinted card - {}]", log::object(game, c));
            game.obj_mut(cx.source_id()).info.push(("imprint".into(), text));
        }
    }
    Some(())
}
