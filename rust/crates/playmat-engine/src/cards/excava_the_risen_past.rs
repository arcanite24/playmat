//! Excava, the Risen Past: "Whenever Excava attacks, return up to one target artifact, creature, or non-Aura
//! enchantment card with mana value 3 or less from your graveyard to the battlefield with a finality counter on it.
//! It's a 1/1 Spirit creature with flying in addition to its other types."

use super::*;
use crate::card::Duration;
use crate::state::Grant;

const CONTINUOUS: &str = "ExcavaTheRisenPast.ExcavaTheRisenPastContinuousEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ExcavaTheRisenPast.ExcavaTheRisenPastEffect", apply),
    Handler::replacement(
        "ExcavaTheRisenPast.ExcavaTheRisenPastContinuousEffect",
        &[EventType::EntersBattlefield],
        applies,
        replace,
    ),
];

/// Returns the targeted card from your graveyard to the battlefield with a finality counter, making it a 1/1 Spirit
/// creature with flying in addition to its other types as it enters.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(o) = cx.obj(0) else { return Some(()) };
    if game.obj(o).zone != Zone::Graveyard || game.obj(o).token || !game.obj(o).def.is_permanent_card() {
        return Some(());
    }
    let handler = serde_json::from_value(serde_json::json!(CONTINUOUS)).ok()?;
    let static_eff = EffectDef::CardStatic {
        handler,
        args: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let before_len = game.card_statics.len();
    cx.run_on(game, d, std::slice::from_ref(&static_eff), vec![Target::Obj(o)]);
    let added_ts = if game.card_statics.len() > before_len {
        game.card_statics.last().map(|r| r.timestamp)
    } else {
        None
    };
    let ret = EffectDef::ReturnFromGraveyardToBattlefieldTargetEffect {
        tapped: false,
        owner: false,
        from_exile: false,
        transformed: false,
        counters: None,
        attacking: false,
    };
    cx.run_on(game, d, &[ret], vec![Target::Obj(o)]);
    if let Some(ts) = added_ts {
        game.card_statics.retain(|r| r.timestamp != ts);
    }
    if d.stopped() {
        return None;
    }
    if game.obj(o).zone == Zone::Battlefield {
        add_counters_by(game, o, "finality", 1, Some(you));
        if !game.has_type(o, CardType::Creature) {
            let add_type = EffectDef::AddCardTypeTargetEffect {
                types: vec![CardType::Creature],
                duration: Duration::WhileOnBattlefield,
            };
            cx.run_on(game, d, &[add_type], vec![Target::Obj(o)]);
        }
    }
    Some(())
}

/// Applies once to the specific card entering the battlefield from this trigger.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    cx.left(game, 1) > 0
        && matches!(cx.targets.first(), Some((Target::Obj(o), zcc)) if *o == id && game.obj(id).zcc <= zcc + 1)
}

/// Makes the entering permanent a 1/1 Spirit creature with flying in addition to its other types before ETB triggers.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(id) = ev.target else { return false };
    cx.set_left(game, 0);
    let at = game.timestamp();
    let zcc = {
        let old = game.obj(id).def.clone();
        let mut def = (*old).clone();
        if !def.types.contains(&CardType::Creature) {
            def.types.push(CardType::Creature);
        }
        let ob = game.obj_mut(id);
        if ob.printed_def.is_none() {
            ob.printed_def = Some(ob.until_end_of_turn_def.clone().unwrap_or(old));
        }
        ob.def = Arc::new(def);
        ob.base_pt = Some((1, 1));
        ob.base_pt_at = at;
        ob.zcc
    };
    game.subtypes_while_there.push((id, zcc, "Spirit".into()));
    Arc::make_mut(&mut game.grants).push(Grant {
        target: id,
        zcc,
        ability: AbilityDef::FlyingAbility,
        until_end_of_turn: false,
        until_turn_of: None,
    });
    false
}
