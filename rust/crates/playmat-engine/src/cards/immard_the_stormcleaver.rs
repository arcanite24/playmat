//! Immard, the Stormcleaver (Guile, Sonic Soldier): "Whenever Immard enters or attacks, put a charge counter on
//! it or remove one from it. When you remove a counter this way, choose one: Immard deals 4 damage to any target; or
//! Immard gains lifelink and indestructible until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ImmardTheStormcleaver.ImmardTheStormcleaverEffect", apply),
    Handler::effect("ImmardTheStormcleaver.ImmardReflexiveEffect", reflexive),
];

const MODE_DAMAGE: &str = "{this} deals 4 damage to any target.";
const MODE_KEYWORDS: &str = "{this} gains lifelink and indestructible until end of turn.";

/// Puts a charge counter on this permanent or removes one; removing one queues the modal reflexive trigger.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let has_charge = game.obj(src).counter("charge") > 0;
    let add = if !has_charge {
        true
    } else {
        let prev = game.yes_no_buttons.replace(("Add".into(), "Remove".into()));
        let pick = choose_use(game, d, you, "Add or remove a charge counter?");
        game.yes_no_buttons = prev;
        pick?
    };
    if add {
        let n = counters_to_add(game, src, "charge", 1, Some(you), true);
        if n > 0 {
            game.obj_mut(src).add_counters("charge", n);
            note(game, EventKind::Counters, Some(you), None, Some(Target::Obj(src)), n);
            counters_put_triggers(game, src, "charge", n, Some(you));
        }
    } else {
        let obj = game.obj_mut(src);
        if let Some((_, count)) = obj.counters.iter_mut().find(|(n, _)| n == "charge") {
            *count -= 1;
        }
        obj.counters.retain(|(_, k)| *k > 0);
        let effect: EffectDef = serde_json::from_value(serde_json::json!({
            "class": "CardEffect",
            "handler": "ImmardTheStormcleaver.ImmardReflexiveEffect",
        }))
        .ok()?;
        let rule = format!("Choose one &mdash;<br>&bull; {MODE_DAMAGE}<br>&bull; {MODE_KEYWORDS}");
        let delayed = crate::state::Delayed {
            rule,
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![effect],
            source_zcc: cx.source.1,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    }
    Some(())
}

/// Resolves the reflexive modal choice: 4 damage to any target, or lifelink and indestructible until end of turn.
fn reflexive(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let choices = vec![MODE_DAMAGE.to_string(), MODE_KEYWORDS.to_string()];
    let q = Query::Choice { message: "Choose one".into(), choices: choices.clone() };
    let pick = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) if choices.contains(&t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if pick == choices[0] {
        let players: Vec<Seat> = (0..game.seats()).filter(|&p| !game.player(p).lost).collect();
        let objs: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| {
                game.has_type(o, CardType::Creature)
                    || game.has_type(o, CardType::Planeswalker)
                    || game.has_type(o, CardType::Battle)
            })
            .collect();
        if players.is_empty() && objs.is_empty() {
            return Some(());
        }
        let target = loop {
            match ask(game, d, you, &Query::Target { players: players.clone(), objs: objs.clone(), required: true }) {
                Answer::Player(p) if players.contains(&p) => break Target::Player(p),
                Answer::Obj(o) if objs.contains(&o) => break Target::Obj(o),
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        deal_damage(game, cx.source_id(), target, 4, false);
    } else if cx.source_on_battlefield(game) {
        let src = cx.source_id();
        let zcc = cx.source.1;
        for ab in [AbilityDef::LifelinkAbility, AbilityDef::IndestructibleAbility] {
            Arc::make_mut(&mut game.grants).push(crate::state::Grant {
                target: src,
                zcc,
                ability: ab,
                until_end_of_turn: true,
                until_turn_of: None,
            });
        }
    }
    Some(())
}
