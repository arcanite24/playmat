//! Demonic Hordes: "At the beginning of your upkeep, unless you pay {B}{B}{B}, tap Demonic Hordes and sacrifice a land
//! of an opponent's choice."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("DemonicHordes.DemonicHordesEffect", apply)];

/// Prompts the controller to pay {B}{B}{B}; if they do not, taps Demonic Hordes and has a chosen opponent pick a land
/// the controller controls to sacrifice.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if choose_use(game, d, you, "Pay {B}{B}{B}?")? {
        if let Ok(cost) = ManaCost::parse("{B}{B}{B}") {
            if pay_mana(game, d, you, &cost) {
                return Some(());
            }
            if d.stopped() {
                return None;
            }
        }
    }
    if cx.source_on_battlefield(game) {
        tap(game, cx.source_id());
    }
    let opponents: Vec<Seat> = (0..game.seats()).filter(|&s| s != you && !game.player(s).lost).collect();
    if opponents.is_empty() {
        return Some(());
    }
    let opponent = loop {
        match ask(game, d, you, &Query::Target { players: opponents.clone(), objs: Vec::new(), required: true }) {
            Answer::Player(p) if opponents.contains(&p) => break p,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == you && game.has_type(p, CardType::Land))
        .collect();
    if lands.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, opponent, &lands, &lands, 1, 1, "land to sacrifice")?;
    if let Some(land) = chosen.first().copied() {
        if game.obj(land).zone == Zone::Battlefield {
            sacrifice(game, land);
        }
    }
    Some(())
}
