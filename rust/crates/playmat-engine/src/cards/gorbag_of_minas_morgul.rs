//! Gorbag of Minas Morgul: "Whenever a Goblin or Orc you control deals combat damage to a player, you may sacrifice
//! it. When you do, choose one: Draw a card; or Create a Treasure token."

use super::*;

const REFLEXIVE_HANDLER: &str = "GorbagOfMinasMorgul.GorbagOfMinasMorgulReflexiveEffect";
const MODE_DRAW: &str = "Draw a card.";
const MODE_TREASURE: &str = "Create a Treasure token.";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("GorbagOfMinasMorgul.GorbagOfMinasMorgulEffect", apply),
    Handler::effect(REFLEXIVE_HANDLER, reflexive).tokens(&["TreasureToken"]),
];

/// Offers to sacrifice the Goblin or Orc that dealt combat damage; if sacrificed, queues the modal reflexive trigger.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let msg = format!("Sacrifice {}?", log::object(game, perm));
    if !choose_use(game, d, you, &msg)? {
        return Some(());
    }
    let zcc = game.obj(perm).zcc;
    sacrifice(game, perm);
    if game.obj(perm).zone == Zone::Battlefield && game.obj(perm).zcc == zcc {
        return Some(());
    }
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardEffect",
        "handler": REFLEXIVE_HANDLER,
    }))
    .ok()?;
    let rule = format!("choose one &mdash;<br>&bull {MODE_DRAW}<br>&bull {MODE_TREASURE}<br>");
    let delayed = Delayed {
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
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}

/// Resolves the reflexive modal choice: draw a card or create a Treasure token.
fn reflexive(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let choices = vec![MODE_DRAW.to_string(), MODE_TREASURE.to_string()];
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
        draw(game, you, 1);
    } else {
        cx.create_tokens(game, d, &cx.tokens[0], 1);
    }
    Some(())
}
