//! Flowstone Sculpture: "{2}, Discard a card: Put a +1/+1 counter on Flowstone Sculpture or Flowstone Sculpture gains
//! flying, first strike, or trample."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FlowstoneSculpture.FlowstoneSculptureEffect", apply)];

const CHOICES: [&str; 4] = ["+1/+1 counter", "Flying", "First Strike", "Trample"];

/// Offers the choice of a +1/+1 counter or a permanent keyword grant while Flowstone Sculpture stays on the
/// battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let choices: Vec<String> = CHOICES.iter().map(|s| (*s).to_string()).collect();
    let q = Query::Choice { message: "Choose ability to add".into(), choices };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) if CHOICES.contains(&t.as_str()) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    if chosen == "+1/+1 counter" {
        put_counters(game, src, "+1/+1", 1, you);
        return Some(());
    }
    // XMage's FlowstoneSculpture.java puts "First Strike" in choices but switches on "First strike",
    // so both "First Strike" and "Trample" grant trample.
    let ability = match chosen.as_str() {
        "Flying" => AbilityDef::FlyingAbility,
        "First strike" => AbilityDef::FirstStrikeAbility,
        _ => AbilityDef::TrampleAbility,
    };
    let zcc = cx.source.1;
    Arc::make_mut(&mut game.grants).push(Grant {
        target: src,
        zcc,
        ability,
        until_end_of_turn: false,
        until_turn_of: None,
    });
    Some(())
}
