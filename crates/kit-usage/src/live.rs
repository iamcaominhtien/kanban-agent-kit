//! Follow one running transcript by byte offset: each poll reads only what was appended.

use crate::index::read_new;
use crate::transcript::SessionAgg;
use std::path::PathBuf;

#[derive(Debug, Default, PartialEq)]
pub struct Delta {
    pub bytes: u64,
    pub messages: u64,
    pub tool_calls: u64,
    pub thinking_ms: u64,
    pub hooks_ok: u64,
    pub hooks_failed: u64,
    /// The file shrank or was replaced, so it was read again from the start.
    pub restarted: bool,
}

#[derive(Debug)]
pub enum PollError {
    /// The transcript is gone (Claude Code deleted it). The aggregate so far stays readable.
    Gone(PathBuf),
    Io(String),
}

pub struct Follower {
    pub path: PathBuf,
    pub agg: SessionAgg,
}

impl Follower {
    pub fn new(path: PathBuf) -> Follower {
        Follower {
            path,
            agg: SessionAgg::default(),
        }
    }

    pub fn poll(&mut self) -> Result<Delta, PollError> {
        let size = match std::fs::metadata(&self.path) {
            Ok(m) => m.len(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(PollError::Gone(self.path.clone()))
            }
            Err(e) => return Err(PollError::Io(e.to_string())),
        };
        let mut restarted = false;
        if size < self.agg.offset {
            self.agg = SessionAgg::default();
            restarted = true;
        }
        let before = (
            self.agg.offset,
            self.agg.models.values().map(|m| m.messages).sum::<u64>(),
            self.agg.tool_calls,
            self.agg.thinking_ms,
            self.agg.hooks_ok,
            self.agg.hooks_failed,
        );
        read_new(&self.path, &mut self.agg).map_err(|e| PollError::Io(e.to_string()))?;
        let after_msgs = self.agg.models.values().map(|m| m.messages).sum::<u64>();
        Ok(Delta {
            bytes: self.agg.offset - before.0,
            messages: after_msgs - before.1,
            tool_calls: self.agg.tool_calls - before.2,
            thinking_ms: self.agg.thinking_ms - before.3,
            hooks_ok: self.agg.hooks_ok - before.4,
            hooks_failed: self.agg.hooks_failed - before.5,
            restarted,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn asst(id: &str, think: u64) -> String {
        format!(
            r#"{{"type":"assistant","sessionId":"s","thinkingDurationMs":{think},"message":{{"id":"{id}","model":"m","content":[{{"type":"tool_use","id":"t{id}","name":"Bash","input":{{}}}}],"usage":{{"output_tokens":2}}}}}}"#
        ) + "\n"
    }

    #[test]
    fn each_poll_reads_only_what_was_appended_and_a_half_line_waits() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("s.jsonl");
        std::fs::write(&f, asst("a", 500)).unwrap();
        let mut fo = Follower::new(f.clone());
        let d1 = fo.poll().unwrap();
        assert_eq!((d1.messages, d1.thinking_ms, d1.tool_calls), (1, 500, 1));
        assert_eq!(fo.poll().unwrap(), Delta::default());
        let line = asst("b", 700);
        let (head, tail) = line.split_at(30);
        let mut h = std::fs::OpenOptions::new().append(true).open(&f).unwrap();
        h.write_all(head.as_bytes()).unwrap();
        assert_eq!(
            fo.poll().unwrap().bytes,
            0,
            "a half-written line is not read"
        );
        h.write_all(tail.as_bytes()).unwrap();
        let d3 = fo.poll().unwrap();
        assert_eq!(
            (d3.bytes, d3.messages, d3.thinking_ms),
            (line.len() as u64, 1, 700)
        );
    }

    #[test]
    fn a_shrunk_file_restarts_and_a_deleted_one_is_gone_with_its_history_kept() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("s.jsonl");
        std::fs::write(&f, asst("a", 1) + &asst("b", 1)).unwrap();
        let mut fo = Follower::new(f.clone());
        fo.poll().unwrap();
        std::fs::write(&f, asst("c", 9)).unwrap();
        let r = fo.poll().unwrap();
        assert!(r.restarted && r.messages == 1);
        std::fs::remove_file(&f).unwrap();
        assert!(matches!(fo.poll(), Err(PollError::Gone(_))));
        assert_eq!(fo.agg.thinking_ms, 9);
    }
}
