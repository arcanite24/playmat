//! `EntersBattlefieldWithXCountersEffect`: enters with X (times an optional multiplier) counters on it.

use super::*;
use crate::card::CounterDef;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("EntersBattlefieldWithXCountersEffect", apply).args(&["counter", "int"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(raw) = cx.args.first() else { return Some(()) };
    let name = raw.rsplit_once(' ').map_or(raw.as_str(), |(n, _)| n);
    let multiplier = cx.arg_int(1).unwrap_or(1);
    let amount = cx.item.x.saturating_mul(multiplier);
    if amount <= 0 || !cx.source_on_battlefield(game) {
        return Some(());
    }
    let e = EffectDef::AddCountersSourceEffect { counter: CounterDef { name: name.to_string(), amount }, amount: None };
    cx.run(game, d, &[e]);
    if d.stopped() {
        return None;
    }
    Some(())
}
