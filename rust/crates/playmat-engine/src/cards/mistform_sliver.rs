//! Mistform Sliver: "All Slivers have '{1}: This permanent becomes the creature type of your choice in addition to its
//! other types until end of turn.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MistformSliver.MistformSliverEffect", apply)];

/// Chooses a creature type and adds it to the source permanent until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let you = cx.controller();
    let q = Query::Choice { message: "Choose a creature type".into(), choices: Vec::new() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
    };
    if log::kept(game) {
        let name = game.obj(src).name().to_string();
        log::inform(game, format!("{name}: {} has chosen {chosen}", log::player(you)));
    }
    game.subtypes_until_eot.push((src, cx.source.1, chosen));
    Some(())
}
