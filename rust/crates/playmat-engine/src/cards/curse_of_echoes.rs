//! Curse of Echoes: "Enchant player. Whenever enchanted player casts an instant or sorcery spell, each other player
//! may copy that spell and may choose new targets for the copy they control."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "CurseOfEchoes.CurseOfEchoesCopyTriggeredAbility",
        "new SpellCastAllTriggeredAbility(new CurseOfEchoesEffect(), StaticFilters.FILTER_SPELL_AN_INSTANT_OR_SORCERY, false, SetTargetPointer.SPELL)",
        enchanted_casts_instant_or_sorcery,
    ),
    Handler::effect("CurseOfEchoes.CurseOfEchoesEffect", apply),
];

fn enchanted_casts_instant_or_sorcery(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(spell_id) = item.cast_spell else {
        return false;
    };
    let Some(enchanted) = game.attached_player(item.card) else {
        return false;
    };
    game.stack
        .iter()
        .find(|s| s.card == spell_id && s.ability.is_none())
        .is_some_and(|s| s.controller == enchanted)
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell_id) = cx.obj(0) else {
        return Some(());
    };
    let Some(original) = game.stack.iter().find(|s| s.card == spell_id && s.ability.is_none()).cloned() else {
        return Some(());
    };
    let you = cx.controller();
    let seats = game.seats();
    for k in 0..seats {
        let p = (you + k) % seats;
        if p == original.controller || game.player(p).lost {
            continue;
        }
        if choose_use(game, d, p, "Copy target spell? You may choose new targets for the copy.")? {
            copy_spell_with(game, d, &original, p, true, false)?;
        }
    }
    Some(())
}
