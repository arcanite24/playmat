//! Surge to Victory: "Exile target instant or sorcery card from your graveyard. Creatures you control get +X/+0 until
//! end of turn, where X is that card's mana value. Whenever a creature you control deals combat damage to a player this
//! turn, copy the exiled card. You may cast the copy without paying its mana cost."

use super::*;

const CAST_EFFECT: &str = "SurgeToVictory.SurgeToVictoryCastEffect";
const CONTROLLED_CREATURE: &str = "SurgeToVictory.ControlledCreature";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SurgeToVictory.SurgeToVictoryExileEffect", apply),
    Handler::effect(CAST_EFFECT, cast_copy),
    Handler::predicate(CONTROLLED_CREATURE, is_controlled_creature),
];

/// Exiles the targeted instant or sorcery card from the controller's graveyard, boosts controlled creatures +X/+0
/// until end of turn, and sets up a delayed trigger to copy and cast the exiled card on combat damage to a player.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let mv = game.obj(card).def.mana_value() as i32;
    game.move_to(card, Zone::Exile);
    let card_zcc = game.obj(card).zcc;
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            !game.obj(id).phased_out && game.obj(id).controller == you && game.has_type(id, CardType::Creature)
        })
        .collect();
    for c in creatures {
        boost(game, c, mv, 0, Duration::EndOfTurn);
    }
    let ability: AbilityDef = serde_json::from_value(serde_json::json!({
        "class": "TriggeredAbility",
        "on": {
            "e": "combat_damage_to_player_all",
            "filter": [{"p": "card", "handler": CONTROLLED_CREATURE}]
        },
        "effects": [{"class": "CardEffect", "handler": CAST_EFFECT}],
        "optional": false,
        "rule": "Whenever a creature you control deals combat damage to a player this turn, copy the exiled card. You may cast the copy without paying its mana cost."
    }))
    .ok()?;
    let mut def = (*game.obj(cx.source_id()).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), you, Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
    game.delayed_triggers.push(crate::state::DelayedTrigger {
        holder,
        source: cx.source,
        targets: vec![vec![Target::Obj(card)]],
        target_zcc: vec![vec![card_zcc]],
        end_of_turn: true,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: false,
    });
    Some(())
}

/// Copies the exiled card saved on the delayed trigger and optionally casts the copy without paying its mana cost.
fn cast_copy(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(holder) = cx.item.from_delayed else { return Some(()) };
    let Some(dt) = game.delayed_triggers.iter().find(|dt| dt.holder == holder) else {
        return Some(());
    };
    let Some(Target::Obj(card)) = dt.targets.first().and_then(|ts| ts.first().copied()) else {
        return Some(());
    };
    let Some(zcc) = dt.target_zcc.first().and_then(|zs| zs.first().copied()) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Exile || game.obj(card).zcc != zcc {
        return Some(());
    }
    let def = game.obj(card).def.clone();
    let copy = game.create_obj(def, you, Zone::Exile);
    Arc::make_mut(&mut game.exile).push(copy);
    game.obj_mut(copy).token = true;
    if choose_use(game, d, you, "Cast the copy of the exiled card?")? {
        cast_free_face(game, d, you, copy);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}

fn is_controlled_creature(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.obj(id).controller == you && game.has_type(id, CardType::Creature)
}
