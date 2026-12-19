//! Wishing Well: "{T}: Put a coin counter on Wishing Well. When you do, you may cast target instant or sorcery card
//! with mana value equal to the number of coin counters on Wishing Well from your graveyard without paying its mana
//! cost. If that spell would be put into your graveyard, exile it instead. Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WishingWell.WishingWellEffect", apply)
    .effects(&["new MayCastTargetCardEffect(CastManaAdjustment.WITHOUT_PAYING_MANA_COST, true)"])];

const RULE: &str = "When you do, you may cast target instant or sorcery card with mana value equal to the number of \
                    coin counters on {this} from your graveyard without paying its mana cost. If that spell would be \
                    put into your graveyard, exile it instead";

/// Puts a coin counter on Wishing Well if it is still on the battlefield, then fires the reflexive trigger targeting
/// an instant or sorcery card in your graveyard with mana value equal to the number of coin counters on it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let src = cx.source_id();
    put_counters(game, src, "coin", 1, you);
    let count = game.obj(src).counter("coin");
    let target: TargetDef = serde_json::from_value(serde_json::json!({
        "class": "TargetCardInGraveyard",
        "filter": [
            {"p": "owner", "who": "you"},
            {"p": "or", "xs": [{"p": "type", "t": "INSTANT"}, {"p": "type", "t": "SORCERY"}]},
            {"p": "mv", "cmp": "EQUAL_TO", "n": count}
        ]
    }))
    .ok()?;
    let delayed = Delayed {
        rule: RULE.to_string(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: cx.effects.to_vec(),
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![target],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}
