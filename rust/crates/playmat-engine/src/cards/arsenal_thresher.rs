//! Arsenal Thresher: "As Arsenal Thresher enters, you may reveal any number of other artifact cards from your hand.
//! Arsenal Thresher enters with a +1/+1 counter on it for each card revealed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ArsenalThresher.ArsenalThresherEffect", apply)];

/// As this enters, asks whether to reveal other artifact cards in hand, reveals any chosen, and adds that many
/// entering +1/+1 counters.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let me = cx.source_id();
    if !choose_use(game, d, you, "Reveal other artifacts in your hand?")? {
        return Some(());
    }
    let hand: Vec<ObjId> = game
        .player(you)
        .hand
        .iter()
        .copied()
        .filter(|c| *c != me && game.obj(*c).is(CardType::Artifact))
        .collect();
    let chosen = if hand.is_empty() {
        let _ = ask(game, d, you, &Query::Cards { objs: Vec::new(), required: false });
        if d.stopped() {
            return None;
        }
        Vec::new()
    } else {
        choose_cards(game, d, you, &hand, &hand, 0, hand.len(), "artifact cards to reveal")?
    };
    if cx.source_on_battlefield(game) && !chosen.is_empty() {
        let zcc = game.obj(me).zcc;
        let shown = chosen.iter().map(|c| (*c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed { source: me, zcc, paren: false, cards: shown });
        add_entering_counters_by(game, me, "+1/+1", chosen.len() as i32, Some(you));
    }
    Some(())
}
