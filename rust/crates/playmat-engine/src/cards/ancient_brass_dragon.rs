//! Ancient Brass Dragon: "Whenever Ancient Brass Dragon deals combat damage to a player, roll a d20. When you do, put
//! any number of target creature cards with total mana value X or less from graveyards onto the battlefield under your
//! control, where X is the result."

use super::*;

const REFLEXIVE_HANDLER: &str = "AncientBrassDragon.AncientBrassDragonReflexiveEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("AncientBrassDragon.AncientBrassDragonEffect", apply),
    Handler::effect("AncientBrassDragon.AncientBrassDragonReflexiveEffect", reflexive),
];

/// Rolls a d20 and queues a reflexive triggered ability carrying the roll result as `x`.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let result = roll_die(game, you, 20, src);
    let Ok(effect) = serde_json::from_value::<EffectDef>(serde_json::json!({
        "class": "CardEffect",
        "handler": REFLEXIVE_HANDLER,
    })) else {
        return Some(());
    };
    let delayed = Delayed {
        rule: format!(
            "put any number of target creature cards with total mana value {result} or less from graveyards onto the battlefield under your control."
        ),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), x: result, ..StackItem::spell(src, you) });
    Some(())
}

/// Lets you choose any number of creature cards from graveyards whose total mana value is at most the die roll, then
/// puts them onto the battlefield under your control.
fn reflexive(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let limit = cx.item.x.max(0);
    let possible: Vec<ObjId> = game
        .players
        .iter()
        .flat_map(|p| p.graveyard.iter().copied())
        .filter(|&c| game.has_type(c, CardType::Creature))
        .collect();
    let mut chosen: Vec<ObjId> = Vec::new();
    let mut used = 0i32;
    loop {
        let left: Vec<ObjId> = possible
            .iter()
            .copied()
            .filter(|c| !chosen.contains(c) && used + game.obj(*c).def.mana_value() as i32 <= limit)
            .collect();
        if left.is_empty() && chosen.is_empty() {
            return Some(());
        }
        let prev_progress = game.target_progress.take();
        game.target_progress = Some(crate::state::TargetProgress {
            chosen_players: Vec::new(),
            chosen_objs: chosen.clone(),
            can_done: true,
        });
        let answer = ask(game, d, you, &Query::Cards { objs: left.clone(), required: false });
        game.target_progress = prev_progress;
        match answer {
            Answer::Obj(o) if chosen.contains(&o) => {
                chosen.retain(|c| *c != o);
                used -= game.obj(o).def.mana_value() as i32;
            }
            Answer::Obj(o) if left.contains(&o) => {
                chosen.push(o);
                used += game.obj(o).def.mana_value() as i32;
            }
            Answer::Stop => return None,
            Answer::Bool(_) => break,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    }
    if !chosen.is_empty() && !put_cards(game, d, you, &chosen, crate::card::PutCards::Battlefield) {
        return None;
    }
    Some(())
}
