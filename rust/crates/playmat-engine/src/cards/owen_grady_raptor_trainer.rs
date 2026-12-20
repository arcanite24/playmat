//! Owen Grady, Raptor Trainer: "Partner with Blue, Loyal Raptor. {T}: Put your choice of a menace, trample, reach, or
//! haste counter on target Dinosaur. Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("OwenGradyRaptorTrainer.OwenGradyRaptorTrainerEffect", apply)];

const CHOICES: [(&str, &str); 4] = [
    ("Menace", "menace"),
    ("Trample", "trample"),
    ("Reach", "reach"),
    ("Haste", "haste"),
];

/// Lets the controller choose a menace, trample, reach, or haste counter and puts one on the target Dinosaur.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let choices: Vec<String> = CHOICES.iter().map(|(label, _)| (*label).to_string()).collect();
    let q = Query::Choice {
        message: "Choose menace, trample, reach, or haste counter".into(),
        choices,
    };
    let counter_name = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => {
                if let Some((_, name)) = CHOICES.iter().find(|(label, _)| *label == t) {
                    break *name;
                }
            }
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    for target in cx.objs(0) {
        if game.obj(target).zone == Zone::Battlefield {
            put_counters(game, target, counter_name, 1, you);
        }
    }
    Some(())
}
