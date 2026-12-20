//! Walking Sponge: "{T}: Target creature loses your choice of flying, first strike, or trample until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WalkingSponge.WalkingSpongeEffect", apply)];

/// Asks the controller to choose flying, first strike, or trample, then removes that ability from the target creature
/// until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let choices = vec!["Flying".to_string(), "First strike".to_string(), "Trample".to_string()];
    let q = Query::Choice { message: "Choose an ability to remove".into(), choices };
    let (label, ability) = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => match t.as_str() {
                "Flying" => break ("flying", AbilityDef::FlyingAbility),
                "First strike" => break ("first strike", AbilityDef::FirstStrikeAbility),
                "Trample" => break ("trample", AbilityDef::TrampleAbility),
                _ => {}
            },
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if log::kept(game) {
        log::inform(game, format!("{} has chosen {label}", log::player(you)));
    }
    let lose = EffectDef::LoseAbilityTargetEffect {
        ability: Box::new(ability),
        until_your_next_turn: false,
    };
    cx.run(game, d, &[lose]);
    if d.stopped() {
        return None;
    }
    Some(())
}
