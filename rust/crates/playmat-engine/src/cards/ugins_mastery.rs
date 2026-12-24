//! Ugin's Mastery: "Whenever you cast a colorless creature spell, manifest the top card of your library. Whenever
//! you attack with creatures with total power 6 or greater, you may turn a face-down creature you control face up."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "UginsMastery.UginsMasteryTriggeredAbility",
        "new AureliaTheLawAboveTriggeredAbility(new UginsMasteryEffect(), 1)",
        attacked_power_six,
    ),
    Handler::effect("UginsMastery.UginsMasteryEffect", turn_face_up_one),
];

fn attacked_power_six(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    if game.active != Some(item.controller) {
        return false;
    }
    if game.combat_groups.is_empty() {
        return false;
    }
    let total: i32 = game
        .combat_groups
        .iter()
        .filter(|g| g.left.is_none())
        .map(|g| g.attacker)
        .filter(|&a| game.obj(a).zone == Zone::Battlefield)
        .map(|a| game.power_toughness(a).0)
        .sum();
    total >= 6
}

fn turn_face_up_one(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let face_down: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.controller == you
                && o.face_down
                && o.face_up.is_some()
                && game.has_type(id, CardType::Creature)
        })
        .collect();
    if face_down.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &face_down, &face_down, 0, 1, "turn face up")?;
    if let Some(&id) = chosen.first() {
        turn_face_up_by(game, id, false, you);
    }
    Some(())
}
