//! The game host (docs/rust/GameHost.md, step D): plays a duel on the Rust engine for the web client, a human
//! against the Rust AI, speaking the client's game protocol (Java's callbacks and answers).

#[cfg(not(target_arch = "wasm32"))]
mod ai_runs;
#[cfg(not(target_arch = "wasm32"))]
pub mod game;
pub mod ids;
pub mod local;
pub mod prompts;
#[cfg(not(target_arch = "wasm32"))]
pub mod record;
#[cfg(not(target_arch = "wasm32"))]
pub mod replay;
pub mod skips;
pub mod tally;
#[cfg(not(target_arch = "wasm32"))]
pub mod timer;

#[cfg(not(target_arch = "wasm32"))]
pub use game::{
    AiEvalInbox, BotPacing, Call, Calls, Ended, Event, HostedGame, LocalAiConfig, Prelude, SeatStart, Start, TableRules,
};
pub use local::{LocalCall, LocalSoloSession, LocalSoloStart};
#[cfg(not(target_arch = "wasm32"))]
pub use timer::Timer;
