//! Master of Ceremonies: "At the beginning of your upkeep, each opponent chooses money, friends, or secrets.
//! For each player who chose money, you and that player each create a Treasure token. For each player who chose
//! friends, you and that player each create a 1/1 green and white Citizen creature token. For each player who chose
//! secrets, you and that player each draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MasterOfCeremonies.MasterOfCeremoniesChoiceEffect", apply)
    .tokens(&["TreasureToken", "CitizenGreenWhiteToken"])];

const CHOICES: [&str; 3] = ["Money", "Friends", "Secrets"];

/// Prompts each opponent to choose Money, Friends, or Secrets, then resolves each group in order (Money, Friends,
/// Secrets), granting the controller and each choosing opponent the matching reward.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(treasure) = cx.tokens.first() else { return Some(()) };
    let Some(citizen) = cx.tokens.get(1) else { return Some(()) };
    let mut money = Vec::new();
    let mut friends = Vec::new();
    let mut secrets = Vec::new();
    let choice_list: Vec<String> = CHOICES.iter().map(|s| (*s).to_string()).collect();
    for opp in game.opponents_of(you) {
        let q = Query::Choice { message: String::new(), choices: choice_list.clone() };
        let chosen = loop {
            match ask(game, d, opp, &q) {
                Answer::Text(t) => {
                    if let Some(&c) = CHOICES.iter().find(|&&s| s == t) {
                        break c;
                    }
                }
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        if log::kept(game) {
            log::inform(game, format!("{} chooses {}", log::player(opp), chosen));
        }
        match chosen {
            "Money" => money.push(opp),
            "Friends" => friends.push(opp),
            "Secrets" => secrets.push(opp),
            _ => {}
        }
    }
    let make_token = |token: &TokenDef| EffectDef::CreateTokenEffect {
        token: token.clone(),
        amount: crate::card::Amount::Fixed(1),
        tapped_and_attacking: false,
        tapped: false,
        attacking: false,
        sacrifice_at_end_of_combat: false,
        sacrifice_at_next_end_step: false,
        haste_until_end_of_turn: false,
        also: None,
        additional_tokens: Vec::new(),
        attach_source: None,
    };
    let treasure_eff = make_token(treasure);
    for opp in money {
        cx.run_as(game, d, std::slice::from_ref(&treasure_eff), you);
        if d.stopped() {
            return None;
        }
        cx.run_as(game, d, std::slice::from_ref(&treasure_eff), opp);
        if d.stopped() {
            return None;
        }
    }
    let citizen_eff = make_token(citizen);
    for opp in friends {
        cx.run_as(game, d, std::slice::from_ref(&citizen_eff), you);
        if d.stopped() {
            return None;
        }
        cx.run_as(game, d, std::slice::from_ref(&citizen_eff), opp);
        if d.stopped() {
            return None;
        }
    }
    for opp in secrets {
        draw(game, you, 1);
        draw(game, opp, 1);
    }
    Some(())
}
