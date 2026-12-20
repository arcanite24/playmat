//! Dire Flail // Dire Blunderbuss: "Equipped creature gets +3/+0 and has 'Whenever this creature attacks, you may
//! sacrifice an artifact other than Dire Blunderbuss. When you do, this creature deals damage equal to its power to
//! target creature.'"

use super::*;
use crate::card::{Filter, Pred, TargetDef};

const ATTACK_HANDLER: &str = "DireFlail.DireBlunderbussAttackEffect";
const DAMAGE_HANDLER: &str = "DireFlail.DireBlunderbussDamageEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::continuous("DireFlail.DireBlunderbussGainAbilityEffect", equipped, Layer::Ability(grant_attack)),
    Handler::effect("DireFlail.DireBlunderbussAttackEffect", attack_effect),
    Handler::effect("DireFlail.DireBlunderbussDamageEffect", deal_power_damage),
];

/// Matches the permanent that Dire Blunderbuss is currently attached to.
fn equipped(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.attached(cx.source) == Some(id)
}

/// Grants the attack trigger to the equipped creature, recording the equipment's identity and zone-change count so
/// the sacrifice cost excludes that specific equipment object.
fn grant_attack(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let eq_id = cx.source;
    let eq_zcc = game.obj(eq_id).zcc;
    let Ok(effect) = serde_json::from_value::<EffectDef>(serde_json::json!({
        "class": "CardEffect",
        "handler": ATTACK_HANDLER,
        "args": [eq_id.0.to_string(), eq_zcc.to_string()],
    })) else {
        return Vec::new();
    };
    vec![AbilityDef::TriggeredAbility {
        on: Trigger::Attacks,
        effects: vec![effect],
        targets: Vec::new(),
        optional: false,
        condition: None,
        trigger_condition: None,
        set_target_pointer: false,
        set_target_pointer_player: false,
        limit_per_turn: None,
        once_each_turn: false,
        modes: Vec::new(),
        mode_count: None,
        that_player_controls: false,
        that_player_name: None,
        that_player_owned: false,
        check: None,
        rule: "Whenever {this} attacks, you may sacrifice an artifact other than {this}. When you do, this creature deals damage equal to its power to target creature.".into(),
    }]
}

/// Handles "you may sacrifice an artifact other than Dire Blunderbuss. When you do, this creature deals damage
/// equal to its power to target creature."
fn attack_effect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let eq_id = ObjId(cx.args.first()?.parse::<u32>().ok()?);
    let eq_zcc: u32 = cx.args.get(1)?.parse().ok()?;
    let artifacts: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            game.obj(o).controller == you
                && game.has_type(o, CardType::Artifact)
                && !(o == eq_id && game.obj(o).zcc == eq_zcc)
        })
        .collect();
    if artifacts.is_empty() {
        return Some(());
    }
    if !choose_use(game, d, you, "Sacrifice an artifact other than the equipment?")? {
        return Some(());
    }
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &artifacts, &artifacts, 1, 1, "artifact to sacrifice")?;
    let Some(&sac) = chosen.first() else {
        return Some(());
    };
    if game.obj(sac).zone != Zone::Battlefield || game.obj(sac).controller != you {
        return Some(());
    }
    sacrifice(game, sac);

    let target = TargetDef::TargetPermanent {
        filter: Filter::of(vec![Pred::Type { t: CardType::Creature }]),
        min: 1,
        max: 1,
        distribute: None,
        x_count: false,
        count: None,
    };
    let dmg_effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": DAMAGE_HANDLER})).ok()?;
    let delayed = Delayed {
        rule: "this creature deals damage equal to its power to target creature.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![dmg_effect],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![target],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}

/// Deals damage equal to the attacking creature's power (or LKI power) to the targeted creature.
fn deal_power_damage(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let amount = source_power(game, cx.source_id());
    deal_damage(game, cx.source_id(), Target::Obj(target), amount, false);
    Some(())
}
