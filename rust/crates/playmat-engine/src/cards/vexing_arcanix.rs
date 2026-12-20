//! Vexing Arcanix: "{3}, {T}: Target player chooses a card name, then reveals the top card of their library. If that
//! card has the chosen name, the player puts it into their hand. Otherwise, the player puts it into their graveyard
//! and Vexing Arcanix deals 2 damage to them."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VexingArcanix.VexingArcanixEffect", apply)];

/// Target player chooses a card name and reveals the top card of their library; matching card goes to hand,
/// otherwise to graveyard and this source deals 2 damage to that player.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let src = cx.source_id();
    let q = Query::Choice { message: "Choose a card name".into(), choices: Vec::new() };
    let chosen = loop {
        match ask(game, d, player, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let Some(card) = game.player(player).library.first().copied() else {
        return Some(());
    };
    let zcc = game.obj(src).zcc;
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc,
        paren: false,
        cards: vec![(card, Zone::Library)],
    });
    if game.obj(card).name() == chosen {
        game.move_to(card, Zone::Hand);
    } else {
        game.move_to(card, Zone::Graveyard);
        deal_damage(game, src, Target::Player(player), 2, false);
    }
    Some(())
}
