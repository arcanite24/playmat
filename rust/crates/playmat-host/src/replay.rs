//! A hosted game's replay, for the web client's History (`ReplayStore`): the file Java's `ReplayRecorder` writes for
//! the games it plays, `<gameId>.ndjson.gz.part`, one event a line: a board snapshot as a spectator sees it with each
//! human's hand beside it (`{"view", "hands": {name: hand}, "t"}`), or a game log line (`{"t", "log"}`). At the end
//! Java lists it (`RustHost.ended`, `ReplayStore.completeHosted`), as it does the replays of its own games.

use flate2::write::GzEncoder;
use flate2::Compression;
use serde_json::{json, Value};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::Instant;

/// `ReplaySettings.MAX_EVENTS_PER_GAME`
const MAX_EVENTS: u32 = 20_000;

pub struct ReplayWriter {
    out: Option<GzEncoder<BufWriter<File>>>,
    started: Instant,
    last: Option<Value>,
    events: u32,
}

impl ReplayWriter {
    pub fn create(path: &Path) -> std::io::Result<ReplayWriter> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let file = BufWriter::new(File::create(path)?);
        Ok(ReplayWriter {
            out: Some(GzEncoder::new(file, Compression::default())),
            started: Instant::now(),
            last: None,
            events: 0,
        })
    }

    fn write(&mut self, mut event: Value) {
        if self.events >= MAX_EVENTS {
            return;
        }
        event["t"] = json!(self.started.elapsed().as_millis() as u64);
        let Some(out) = self.out.as_mut() else { return };
        // (in one piece: written straight to the encoder, every key and comma is a call of its own to the compressor)
        let mut line = event.to_string();
        line.push('\n');
        if out.write_all(line.as_bytes()).is_err() {
            // nothing more can be written; what was is kept
            self.out = None;
            return;
        }
        self.events += 1;
    }

    /// A board snapshot: the first human's view, every human's hand beside it by name (a spectator's view has
    /// none); hidden information and face-down card identities are scrubbed; the same board again isn't written
    pub fn frame(&mut self, view: &Value, hands: &[(String, Value)]) {
        let mut view = view.clone();
        if let Some(v) = view.as_object_mut() {
            v.remove("myHand");
            v.remove("events");
            v.remove("lookedAt");
            v.remove("opponentHands");
            v.remove("watchedHands");
            v.remove("canPlayObjects");
            if let Some(stack) = v.get_mut("stack") {
                scrub_face_down_map(stack);
            }
            if let Some(Value::Array(zones)) = v.get_mut("exiles") {
                for z in zones {
                    scrub_face_down_map(z);
                }
            }
            if let Some(Value::Array(players)) = v.get_mut("players") {
                for p in players {
                    if let Some(po) = p.as_object_mut() {
                        po.remove("libraryCards");
                        po.remove("topCard");
                    }
                    if let Some(bf) = p.get_mut("battlefield") {
                        scrub_face_down_map(bf);
                    }
                    if let Some(exile) = p.get_mut("exile") {
                        scrub_face_down_map(exile);
                    }
                }
            }
        }
        let mut all = serde_json::Map::new();
        for (name, hand) in hands {
            all.insert(name.clone(), hand.clone());
        }
        let frame = json!({"view": view, "hands": all});
        if self.last.as_ref() == Some(&frame) {
            return;
        }
        self.last = Some(frame.clone());
        self.write(frame);
    }

    /// A game log line, the `ChatMessage` the client was sent
    pub fn log(&mut self, message: &Value) {
        self.write(json!({"log": message}));
    }

    /// The end: the file is complete, and the events in it (0: nothing, or it couldn't be written)
    pub fn finish(&mut self) -> u32 {
        let Some(out) = self.out.take() else { return 0 };
        match out.finish().and_then(|mut f| f.flush()) {
            Ok(()) => self.events,
            Err(_) => 0,
        }
    }
}

/// Strips hidden face-down card identities (`secondCardFace`, `original`, `alternateName`, and controller-revealed
/// name suffixes after `": "`) from a map of card views.
fn scrub_face_down_map(map: &mut Value) {
    let Some(objs) = map.as_object_mut() else { return };
    for card in objs.values_mut() {
        let Some(c) = card.as_object_mut() else { continue };
        let face_down = c.get("faceDown").and_then(Value::as_bool).unwrap_or(false)
            || c.get("isFaceDown").and_then(Value::as_bool).unwrap_or(false);
        if face_down {
            c.remove("secondCardFace");
            c.remove("original");
            c.remove("alternateName");
            if let Some(prefix) =
                c.get("name").and_then(Value::as_str).and_then(|name| name.split_once(": ")).map(|(p, _)| p.to_string())
            {
                c.insert("name".into(), json!(prefix));
                c.insert("displayName".into(), json!(prefix));
                c.insert("displayFullName".into(), json!(prefix));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ReplayWriter;
    use flate2::read::GzDecoder;
    use serde_json::{json, Value};
    use std::fs::File;
    use std::io::{BufRead, BufReader};

    fn hidden_card(kind: &str, secret: &str, flag: &str) -> Value {
        let full = format!("{kind}: {secret}");
        json!({
            "name": full,
            "displayName": full,
            "displayFullName": full,
            "alternateName": secret,
            flag: true,
            "secondCardFace": {"name": secret},
            "original": {"name": secret},
        })
    }

    #[test]
    fn frame_scrubs_hidden_fields_and_face_down_identities() {
        let path = std::env::temp_dir().join(format!("playmat-replay-scrub-{}.ndjson.gz", std::process::id()));
        let mut writer = ReplayWriter::create(&path).expect("create replay");
        let view = json!({
            "myHand": {"c1": {"name": "Secret"}},
            "events": [{"kind": "DRAW", "targetId": "c1"}],
            "lookedAt": [{"name": "Top"}],
            "opponentHands": {"Bob": {"c2": {"name": "Counterspell"}}},
            "watchedHands": {"Bob": {"c2": {"name": "Counterspell"}}},
            "canPlayObjects": {"objects": {"c1": {}}},
            "stack": {
                "s1": hidden_card("Morph", "Secret Spell", "faceDown"),
            },
            "exiles": [
                {
                    "e1": hidden_card("Foretell", "Saw It Coming", "isFaceDown"),
                    "up": {
                        "name": "Exiled Bear",
                        "displayName": "Exiled Bear",
                        "displayFullName": "Exiled Bear",
                        "alternateName": "Grizzly Bears",
                        "faceDown": false,
                    }
                }
            ],
            "players": [
                {
                    "battlefield": {
                        "b1": hidden_card("Manifest", "Emrakul", "faceDown"),
                    },
                    "exile": {
                        "pe1": hidden_card("Foretell", "Doomskar", "faceDown"),
                        "pe2": hidden_card("Face Down", "Gonti Pick", "faceDown"),
                    },
                    "libraryCards": {"Black Lotus": 1},
                    "topCard": {"name": "Ancestral Recall"}
                }
            ]
        });
        let hands = vec![("Alice".to_string(), json!({"c1": {"name": "Mountain"}}))];
        writer.frame(&view, &hands);
        assert_eq!(writer.finish(), 1);

        let reader = BufReader::new(GzDecoder::new(File::open(&path).expect("open replay")));
        let line = reader.lines().next().expect("line").expect("read line");
        let _ = std::fs::remove_file(&path);
        let parsed: Value = serde_json::from_str(&line).expect("json");
        let v = &parsed["view"];

        for key in ["myHand", "events", "lookedAt", "opponentHands", "watchedHands", "canPlayObjects"] {
            assert!(v.get(key).is_none(), "replay view must strip {key}");
        }
        assert_eq!(parsed["hands"]["Alice"]["c1"]["name"], json!("Mountain"));

        assert!(v["players"][0].get("libraryCards").is_none(), "replay view must strip players[*].libraryCards");
        assert!(v["players"][0].get("topCard").is_none(), "replay view must strip players[*].topCard");

        for (card, expected) in [
            (&v["stack"]["s1"], "Morph"),
            (&v["exiles"][0]["e1"], "Foretell"),
            (&v["players"][0]["battlefield"]["b1"], "Manifest"),
            (&v["players"][0]["exile"]["pe1"], "Foretell"),
            (&v["players"][0]["exile"]["pe2"], "Face Down"),
        ] {
            assert_eq!(card["name"], json!(expected));
            assert_eq!(card["displayName"], json!(expected));
            assert_eq!(card["displayFullName"], json!(expected));
            assert!(card.get("secondCardFace").is_none());
            assert!(card.get("original").is_none());
            assert!(card.get("alternateName").is_none());
        }
        assert_eq!(v["exiles"][0]["up"]["name"], json!("Exiled Bear"));
        assert_eq!(v["exiles"][0]["up"]["alternateName"], json!("Grizzly Bears"));
    }
}
