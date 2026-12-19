//! Tribal Unity: "Creatures of the creature type of your choice get +X/+X until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TribalUnity.TribalUnityEffect", apply)];

/// Chooses a creature type and gives all creatures of that type +X/+X until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let q = Query::Choice { message: "Choose a creature type".into(), choices: Vec::new() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let boost = cx.arg_amount(game, 0).unwrap_or(cx.item.x);
    if log::kept(game) {
        log::inform(game, format!("{} chosen type: {chosen}", log::object(game, cx.source_id())));
    }
    let e: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "BoostAllEffect",
        "power": boost,
        "toughness": boost,
        "duration": "EndOfTurn",
        "exclude_source": false,
        "filter": [{"p": "type", "t": "CREATURE"}, {"p": "subtype", "s": chosen}]
    }))
    .ok()?;
    cx.run(game, d, &[e]);
    Some(())
}
