//! Kodama of the East Tree: "Whenever another permanent you control enters, if it wasn't put onto the battlefield
//! with this ability, you may put a permanent card with equal or lesser mana value from your hand onto the
//! battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("KodamaOfTheEastTree.KodamaOfTheEastTreeCondition", not_put_with_this),
    Handler::effect("KodamaOfTheEastTree.KodamaOfTheEastTreeEffect", apply),
];

fn not_put_with_this(game: &Game, _you: Seat, source: ObjId) -> bool {
    let item = game.checking_item.as_ref().or(game.resolving_item.as_ref());
    let Some(entering) = item.and_then(|i| i.entering) else { return false };
    let src_zcc = item.and_then(|i| i.ability.map(|(_, z)| z)).unwrap_or_else(|| game.obj(source).zcc);
    let ent_zcc = game.obj(entering).zcc;
    let key = format!("kodama:{}:{src_zcc}:{ent_zcc}", source.0);
    game.get_game_watch(&key, entering) == 0
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(entering) = cx.item.entering else { return Some(()) };
    let o = game.obj(entering);
    let mv = if o.zone == Zone::Battlefield {
        o.def.mana_value()
    } else {
        o.lki_def.as_ref().unwrap_or(&o.def).mana_value()
    };
    let cands: Vec<ObjId> = game
        .player(you)
        .hand
        .iter()
        .copied()
        .filter(|&c| {
            let def = &game.obj(c).def;
            def.is_permanent_card() && def.mana_value() <= mv
        })
        .collect();
    if cands.is_empty() || !choose_use(game, d, you, "Put a permanent card onto the battlefield?")? {
        return Some(());
    }
    let chosen = choose_cards(
        game,
        d,
        you,
        &cands,
        &cands,
        1,
        1,
        &format!("a permanent card with mana value {mv} or less"),
    )?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Hand {
            let src = cx.source;
            let next_zcc = game.obj(card).zcc + 1;
            let key = format!("kodama:{}:{}:{next_zcc}", src.0 .0, src.1);
            game.inc_game_watch(&key, card, 1);
            enter_battlefield(game, d, card, you, false);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
