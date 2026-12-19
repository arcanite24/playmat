//! Cait, Cage Brawler: "Whenever Cait attacks, you and defending player each draw a card, then discard a card. Put
//! two +1/+1 counters on Cait if you discarded the card with the greatest mana value among those cards or tied for
//! greatest."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CaitCageBrawler.CaitCageBrawlerEffect", apply)];

/// Matches XMage's `CaitCageBrawlerEffect`: each player draws then chooses a card to discard, the opponent discards
/// first, then the controller discards, and two +1/+1 counters are added if `mvController > mvOpponent`.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let rule = item_rule(game, cx.item);
    draw(game, you, 1);
    let opp = cx.player(0);
    if let Some(p) = opp {
        draw(game, p, 1);
    }

    let mut mv_ctrl = i32::MIN;
    let mut card_ctrl: Option<ObjId> = None;
    let ctrl_hand: Vec<ObjId> = game.player(you).hand.clone();
    if !ctrl_hand.is_empty() {
        if let Some(&c) = choose_cards(game, d, you, &ctrl_hand, &ctrl_hand, 1, 1, &rule)?.first() {
            card_ctrl = Some(c);
            mv_ctrl = game.obj(c).def.mana_value() as i32;
        }
    }

    let mut mv_opp = i32::MIN;
    let mut card_opp: Option<ObjId> = None;
    if let Some(p) = opp {
        let opp_hand: Vec<ObjId> = game.player(p).hand.clone();
        if !opp_hand.is_empty() {
            if let Some(&c) = choose_cards(game, d, p, &opp_hand, &opp_hand, 1, 1, &rule)?.first() {
                card_opp = Some(c);
                mv_opp = game.obj(c).def.mana_value() as i32;
            }
        }
    }

    if let (Some(p), Some(c)) = (opp, card_opp) {
        discard_card(game, p, c);
    }
    if let Some(c) = card_ctrl {
        discard_card(game, you, c);
        // Matches XMage's strict `mvController > mvOpponent` check.
        if mv_ctrl > mv_opp && cx.source_on_battlefield(game) {
            add_counters_by(game, cx.source_id(), "+1/+1", 2, Some(you));
        }
    }
    Some(())
}
