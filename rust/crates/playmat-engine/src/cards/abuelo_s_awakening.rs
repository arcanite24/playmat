//! Abuelo's Awakening: "Return target artifact or non-Aura enchantment card from your graveyard to the battlefield
//! with X additional +1/+1 counters on it. It's a 1/1 Spirit creature with flying in addition to its other types."

use super::*;
use crate::card::Duration;
use crate::state::Grant;

const CONTINUOUS: &str = "AbuelosAwakening.AbuelosAwakeningContinuousEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("AbuelosAwakening.AbuelosAwakeningEffect", apply),
    Handler::replacement(
        "AbuelosAwakening.AbuelosAwakeningContinuousEffect",
        &[EventType::EntersBattlefield],
        applies,
        replace,
    ),
];

/// Returns the targeted artifact or non-Aura enchantment card(s) from your graveyard with X additional +1/+1 counters,
/// making each a 1/1 Spirit creature with flying in addition to its other types as it enters.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x = cx.item.x;
    let mut targets = Vec::new();
    for i in 0..cx.legal.len() {
        for o in cx.objs(i) {
            if game.obj(o).zone == Zone::Graveyard && !targets.contains(&o) {
                targets.push(o);
            }
        }
    }
    if targets.is_empty() {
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
    let mut counter_entries: Vec<(ObjId, u32)> = Vec::new();
    let mut static_ts: Vec<u64> = Vec::new();
    for &o in &targets {
        let zcc = game.obj(o).zcc;
        if x > 0 {
            game.enter_counters.push((o, zcc, x));
            counter_entries.push((o, zcc));
        }
        let before_len = game.card_statics.len();
        cx.run_on(game, d, std::slice::from_ref(&static_eff), vec![Target::Obj(o)]);
        if game.card_statics.len() > before_len {
            if let Some(r) = game.card_statics.last() {
                static_ts.push(r.timestamp);
            }
        }
    }
    let ret = EffectDef::ReturnFromGraveyardToBattlefieldTargetEffect {
        tapped: false,
        owner: false,
        from_exile: false,
        transformed: false,
        counters: None,
        attacking: false,
    };
    cx.run_on(game, d, &[ret], targets.iter().copied().map(Target::Obj).collect());
    for (o, zcc) in counter_entries {
        game.enter_counters.retain(|(id, z, _)| !(*id == o && *z == zcc));
    }
    if !static_ts.is_empty() {
        game.card_statics.retain(|r| !static_ts.contains(&r.timestamp));
    }
    if d.stopped() {
        return None;
    }
    // If an as-enters copy effect replaced the permanent's definition after our replacement ran, restore Creature type.
    for o in targets {
        if game.obj(o).zone == Zone::Battlefield && !game.has_type(o, CardType::Creature) {
            let add_type = EffectDef::AddCardTypeTargetEffect {
                types: vec![CardType::Creature],
                duration: Duration::WhileOnBattlefield,
            };
            cx.run_on(game, d, &[add_type], vec![Target::Obj(o)]);
        }
    }
    Some(())
}

/// Applies once to the specific card entering the battlefield from this spell's effect.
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
