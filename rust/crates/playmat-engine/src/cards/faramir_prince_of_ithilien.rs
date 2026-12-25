//! Faramir, Prince of Ithilien: "At the beginning of your end step, choose an opponent. At the beginning of that
//! player's next end step, you draw a card if they didn't attack you that turn. Otherwise, create three 1/1 white
//! Human Soldier creature tokens."

use super::*;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("FaramirPrinceOfIthilien.FaramirPrinceOfIthilienEffect", schedule_choice),
    Handler::effect("FaramirPrinceOfIthilien.FaramirPrinceOfIthilienDelayedEffect", resolve_delayed),
];

fn schedule_choice(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opps: Vec<Seat> = (0..game.seats()).filter(|&s| s != you).collect();
    if opps.is_empty() {
        return Some(());
    }
    let chosen = if opps.len() == 1 {
        opps[0]
    } else {
        loop {
            match ask(game, d, you, &Query::Target { players: opps.clone(), objs: Vec::new(), required: true }) {
                Answer::Player(p) if opps.contains(&p) => break p,
                Answer::Stop => return None,
                _ => {}
            }
        }
    };
    let Ok(handler) = serde_json::from_value::<EffectHandler>(serde_json::json!(
        "FaramirPrinceOfIthilien.FaramirPrinceOfIthilienDelayedEffect"
    )) else {
        return Some(());
    };
    let src = cx.source_id();
    let src_zcc = cx.source.1;
    let delayed = Delayed {
        rule: "At the beginning of that player's next end step, draw a card if they didn't attack you that turn; otherwise create three 1/1 white Human Soldier creature tokens.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::CardEffect {
            handler,
            args: vec![chosen.to_string()],
            tokens: Vec::new(),
            effects: Vec::new(),
            filters: Vec::new(),
        }],
        source_zcc: src_zcc,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}

fn resolve_delayed(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.args.first().and_then(|s| s.parse::<Seat>().ok()) else {
        return Some(());
    };
    let attacked_you = game
        .watch
        .attacked_players
        .iter()
        .any(|&(a, _, defender)| defender == you && game.obj(a).controller == opp);
    if attacked_you {
        if let Ok(soldier) = serde_json::from_value::<TokenDef>(serde_json::json!({
            "name": "Human Soldier",
            "types": ["CREATURE"],
            "colors": ["W"],
            "subtypes": ["Human", "Soldier"],
            "power": 1,
            "toughness": 1
        })) {
            cx.create_tokens(game, d, &soldier, 3);
            if d.stopped() {
                return None;
            }
        }
    } else {
        draw_one(game, you, &[]);
    }
    Some(())
}
