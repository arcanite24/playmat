//! Vial Smasher the Fierce: "Whenever you cast your first spell each turn, choose an opponent at random. Vial Smasher
//! deals damage equal to that spell's mana value to that player or a planeswalker that player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "VialSmasherTheFierce.VialSmasherTheFierceTriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new VialSmasherTheFierceEffect(), false)",
        first_spell_this_turn,
    ),
    Handler::effect("VialSmasherTheFierce.VialSmasherTheFierceEffect", apply),
];

fn first_spell_this_turn(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    game.watch.spells.iter().filter(|s| s.caster == t.controller).count() == 1
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let damage = cx
        .item
        .cast_spell
        .and_then(|sp| game.watch.spells.iter().rev().find(|s| s.card == sp).map(|s| s.mv))
        .unwrap_or_else(|| {
            game.watch.spells.iter().find(|s| s.caster == you).map(|s| s.mv).unwrap_or(0)
        });
    if damage <= 0 {
        return Some(());
    }
    let opponents: Vec<Seat> = (0..game.seats()).filter(|&s| s != you && !game.player(s).lost).collect();
    if opponents.is_empty() {
        return Some(());
    }
    let opp = opponents[game.rng.next_int_bound(opponents.len() as i32) as usize];
    if log::kept(game) {
        log::inform(game, format!("{} was chosen at random.", log::player(opp)));
    }
    let pws: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == opp && game.has_type(id, CardType::Planeswalker))
        .collect();
    let src = cx.source_id();
    if !pws.is_empty() && choose_use(game, d, you, &format!("Deal {damage} damage to a planeswalker {} controls instead?", log::player(opp)))? {
        let chosen = choose_cards(game, d, you, &pws, &pws, 1, 1, "planeswalker to deal damage to")?;
        if let Some(&pw) = chosen.first() {
            deal_damage(game, src, Target::Obj(pw), damage, false);
            return Some(());
        }
    }
    deal_damage(game, src, Target::Player(opp), damage, false);
    Some(())
}
