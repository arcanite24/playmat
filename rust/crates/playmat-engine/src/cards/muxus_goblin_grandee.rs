//! Muxus, Goblin Grandee: "When Muxus, Goblin Grandee enters the battlefield, reveal the top six cards of your
//! library. Put all Goblin creature cards with mana value 5 or less from among them onto the battlefield and the rest
//! on the bottom of your library in a random order. Whenever Muxus attacks, it gets +1/+1 until end of turn for each
//! other Goblin you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MuxusGoblinGrandee.MuxusGoblinGrandeeEffect", apply)];

/// Reveals the top six cards of the controller's library, puts all Goblin creature cards with mana value 5 or less
/// onto the battlefield, and puts the rest (plus any blocked from entering) on the bottom in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game.player(you).library.iter().take(6).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let mut to_battlefield = Vec::new();
    let mut to_bottom = Vec::new();
    for c in cards {
        let o = game.obj(c);
        if o.is(CardType::Creature)
            && o.def.subtypes.iter().any(|s| s == "Goblin")
            && o.def.mana_value() <= 5
        {
            to_battlefield.push(c);
        } else {
            to_bottom.push(c);
        }
    }
    for &c in &to_battlefield {
        put_onto_battlefield(game, d, c, you);
        if d.stopped() {
            return None;
        }
    }
    for c in to_battlefield {
        if game.obj(c).zone == Zone::Library {
            to_bottom.push(c);
        }
    }
    if !put_cards(game, d, you, &to_bottom, crate::card::PutCards::BottomRandom) {
        return None;
    }
    Some(())
}
