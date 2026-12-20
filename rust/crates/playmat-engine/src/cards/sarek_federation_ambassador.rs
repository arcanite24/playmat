//! Sarek, Federation Ambassador: "Federation - At the beginning of combat on your turn, draw a card for every five
//! creature types among non-Borg creatures you control. If you draw three or more cards this way, put two +1/+1
//! counters on each creature you control."

use super::*;
use std::collections::HashSet;

pub const HANDLERS: &[Handler] = &[Handler::effect("SarekFederationAmbassador.SarekFederationAmbassadorEffect", apply)];

/// Counts distinct creature types among non-Borg creatures controlled by `you`, draws `count / 5` cards, and if three
/// or more cards were drawn, puts two +1/+1 counters on each creature `you` controls.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut types: HashSet<String> = HashSet::new();
    for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if game.obj(p).controller != you || !game.has_type(p, CardType::Creature) || game.has_subtype(p, "Borg") {
            continue;
        }
        for s in game.added_subtypes(p) {
            if !crate::card::NON_CREATURE_TYPES.contains(&s) {
                types.insert(s.to_string());
            }
        }
        let o = game.obj(p);
        let list = if let Some(ct) = o.creature_types.as_ref() { ct } else { &o.def.subtypes };
        for s in list {
            if !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()) {
                types.insert(s.clone());
            }
        }
    }
    let to_draw = types.len() / 5;
    let before = game.player(you).drawn;
    if to_draw > 0 {
        draw(game, you, to_draw);
    }
    let drawn = game.player(you).drawn.saturating_sub(before);
    if drawn >= 3 {
        for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
            if game.obj(p).controller == you && game.has_type(p, CardType::Creature) {
                put_counters(game, p, "+1/+1", 2, you);
            }
        }
    }
    Some(())
}
