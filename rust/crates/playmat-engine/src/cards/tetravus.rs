//! Tetravus: "At the beginning of your upkeep, you may remove any number of +1/+1 counters from Tetravus. If you do,
//! create that many 1/1 colorless Tetravite artifact creature tokens. They each have flying and 'This creature can't
//! be enchanted.'"

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("Tetravus.TetravusCreateTokensEffect", apply).tokens(&["TetraviteToken"])];

/// Lets the controller remove 0..N +1/+1 counters from Tetravus and creates that many Tetravite tokens, marking
/// them with the source object and zone-change count.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let available = game.obj(src).counter("+1/+1");
    if available <= 0 {
        return Some(());
    }
    let remove = loop {
        match ask(game, d, you, &Query::Amount { min: 0, max: available }) {
            Answer::Int(n) if (0..=available).contains(&n) => break n,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if remove > 0 {
        game.obj_mut(src).add_counters("+1/+1", -remove);
    }
    let first = game.objs.len();
    if remove > 0 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, remove);
            if d.stopped() {
                return None;
            }
        }
    }
    let mark = format!("tetravus:{}:{}", src.0, cx.source.1);
    for i in first..game.objs.len() {
        let id = ObjId(i as u32);
        if game.obj(id).token && game.obj(id).zone == Zone::Battlefield {
            let tz = game.obj(id).zcc;
            game.obj_mut(id).marks.push(mark.clone());
            game.linked_tokens.push((src, cx.source.1, id, tz));
        }
    }
    Some(())
}
