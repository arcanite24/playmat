//! Gorbag of Minas Morgul: "Whenever a Goblin or Orc you control deals combat damage to a player, you may sacrifice
//! it. When you do, choose one: Draw a card; or Create a Treasure token."

use super::*;

const REFLEXIVE_HANDLER: &str = "GorbagOfMinasMorgul.GorbagOfMinasMorgulReflexiveEffect";
const MODE_DRAW: &str = "Draw a card.";
const MODE_TREASURE: &str = "Create a Treasure token.";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("GorbagOfMinasMorgul.GorbagOfMinasMorgulEffect", apply).tokens(&["TreasureToken"]),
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
    let handler = serde_json::from_value(serde_json::json!(REFLEXIVE_HANDLER)).ok()?;
    let effect = EffectDef::CardEffect {
        handler,
        args: Vec::new(),
        tokens: cx.tokens.to_vec(),
        effects: Vec::new(),
        filters: Vec::new(),
    };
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
    let modes = vec![(MODE_DRAW.to_string(), Vec::new()), (MODE_TREASURE.to_string(), Vec::new())];
    game.pending.push(StackItem {
        delayed: Some(Arc::new(delayed)),
        delayed_modes: modes,
        ..StackItem::spell(cx.source_id(), you)
    });
    Some(())
}

/// Resolves the reflexive modal choice: draw a card or create a Treasure token.
fn reflexive(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if cx.item.modes.first().copied().unwrap_or(0) == 0 {
        draw(game, you, 1);
    } else if let Some(token) = cx.tokens.first() {
        cx.create_tokens(game, d, token, 1);
    } else if let Ok(token) = serde_json::from_value::<crate::card::TokenDef>(serde_json::json!({
        "class": "TreasureToken",
        "name": "Treasure Token",
        "types": ["ARTIFACT"],
        "subtypes": ["Treasure"],
        "colors": [],
        "abilities": [{
            "class": "AnyColorManaAbility",
            "cost": [{"class": "SacrificeSourceCost"}],
            "rule": "{T}, Sacrifice this artifact: Add one mana of any color."
        }]
    })) {
        cx.create_tokens(game, d, &token, 1);
    }
    Some(())
}
