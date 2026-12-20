//! Azra Oddsmaker: "At the beginning of combat on your turn, you may discard a card. If you do, choose a creature.
//! Whenever that creature deals combat damage to a player this turn, you draw two cards."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("AzraOddsmaker.AzraOddsmakerEffect", apply),
    Handler::predicate("AzraOddsmaker.ChosenCreature", is_chosen_creature),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.has_type(p, CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let picked = choose_cards(game, d, you, &creatures, &creatures, 1, 1, "Choose a creature")?;
    let Some(&chosen) = picked.first() else { return Some(()) };
    if game.obj(chosen).zone != Zone::Battlefield {
        return Some(());
    }
    let creature_name = game.obj(chosen).name().to_string();
    let rule = format!(
        "Whenever {creature_name} deals combat damage to a player this turn, you draw two cards"
    );
    let ability: AbilityDef = serde_json::from_value(serde_json::json!({
        "class": "TriggeredAbility",
        "on": {
            "e": "combat_damage_to_player_all",
            "filter": [{"p": "card", "handler": "AzraOddsmaker.ChosenCreature"}],
        },
        "effects": [{"class": "DrawCardSourceControllerEffect", "amount": 2}],
        "rule": rule,
    }))
    .expect("AzraOddsmaker delayed trigger");
    let mut def = (*game.obj(cx.source_id()).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), you, Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
    let zcc = game.obj(chosen).zcc;
    game.delayed_triggers.push(crate::state::DelayedTrigger {
        holder,
        source: cx.source,
        targets: vec![vec![Target::Obj(chosen)]],
        target_zcc: vec![vec![zcc]],
        end_of_turn: true,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: false,
    });
    Some(())
}

fn is_chosen_creature(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(holder) = source else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|dt| dt.holder == holder) else {
        return false;
    };
    let zcc = game.obj(id).zcc;
    dt.targets.first().zip(dt.target_zcc.first()).is_some_and(|(ts, zs)| {
        ts.iter().zip(zs.iter()).any(|(t, z)| *t == Target::Obj(id) && *z == zcc)
    })
}
