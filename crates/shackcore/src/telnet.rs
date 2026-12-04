//! Just enough telnet for DX cluster nodes: strip option negotiation from the byte stream,
//! refuse every option, and recognise a login prompt.

const IAC: u8 = 255;
const SE: u8 = 240;
const SB: u8 = 250;
const WILL: u8 = 251;
const WONT: u8 = 252;
const DO: u8 = 253;
const DONT: u8 = 254;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum State {
    #[default]
    Data,
    Iac,
    Verb(u8),
    Sub,
    SubIac,
}

/// Removes telnet commands from incoming bytes. Keeps its state between calls, because a
/// command can be split across two reads.
#[derive(Debug, Default)]
pub struct TelnetFilter {
    state: State,
}

impl TelnetFilter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Processes one read. Returns the data bytes, and the bytes to send back to refuse any
    /// options the node offered (`DO x` is answered `WONT x`, `WILL x` is answered `DONT x`).
    pub fn feed(&mut self, input: &[u8]) -> (Vec<u8>, Vec<u8>) {
        let mut data = Vec::with_capacity(input.len());
        let mut reply = Vec::new();
        for &b in input {
            self.state = match (self.state, b) {
                (State::Data, IAC) => State::Iac,
                (State::Data, _) => {
                    data.push(b);
                    State::Data
                }
                (State::Iac, IAC) => {
                    data.push(IAC);
                    State::Data
                }
                (State::Iac, WILL | WONT | DO | DONT) => State::Verb(b),
                (State::Iac, SB) => State::Sub,
                (State::Iac, _) => State::Data,
                (State::Verb(verb), option) => {
                    match verb {
                        DO => reply.extend_from_slice(&[IAC, WONT, option]),
                        WILL => reply.extend_from_slice(&[IAC, DONT, option]),
                        _ => {}
                    }
                    State::Data
                }
                (State::Sub, IAC) => State::SubIac,
                (State::Sub, _) => State::Sub,
                (State::SubIac, SE) => State::Data,
                (State::SubIac, _) => State::Sub,
            };
        }
        (data, reply)
    }
}

/// Whether text (a whole line, or the unfinished end of the buffer) is the node asking for
/// a callsign.
pub fn looks_like_login_prompt(text: &str) -> bool {
    let t = text.trim().to_ascii_lowercase();
    if t.is_empty() {
        return false;
    }
    t.contains("login:")
        || t.contains("call:")
        || t.contains("callsign:")
        || t.contains("your call")
        || t.contains("please enter")
        || t.ends_with(':')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negotiation_is_removed_and_refused() {
        let mut f = TelnetFilter::new();
        let (data, reply) = f.feed(&[IAC, DO, 1, b'h', b'i', IAC, WILL, 3, b'!']);
        assert_eq!(data, b"hi!");
        assert_eq!(reply, [IAC, WONT, 1, IAC, DONT, 3]);
    }

    #[test]
    fn a_command_split_across_reads_is_still_removed() {
        let mut f = TelnetFilter::new();
        let (a, ra) = f.feed(&[b'a', IAC]);
        let (b, rb) = f.feed(&[DO]);
        let (c, rc) = f.feed(&[24, b'b']);
        assert_eq!([a, b, c].concat(), b"ab");
        assert!(ra.is_empty() && rb.is_empty());
        assert_eq!(rc, [IAC, WONT, 24]);
    }

    #[test]
    fn escaped_iac_is_data_and_subnegotiation_is_skipped() {
        let mut f = TelnetFilter::new();
        let (data, reply) = f.feed(&[b'x', IAC, IAC, IAC, SB, 24, 1, IAC, SE, b'y']);
        assert_eq!(data, [b'x', IAC, b'y']);
        assert!(reply.is_empty());
    }

    #[test]
    fn wont_and_dont_need_no_answer() {
        let mut f = TelnetFilter::new();
        let (data, reply) = f.feed(&[IAC, WONT, 1, IAC, DONT, 1, b'k']);
        assert_eq!(data, b"k");
        assert!(reply.is_empty());
    }

    #[test]
    fn login_prompts_are_recognised() {
        for p in [
            "login:",
            "Please enter your call: ",
            "Enter your callsign:",
            "call:",
            "Welcome. Who are you:",
        ] {
            assert!(looks_like_login_prompt(p), "{p}");
        }
        for p in [
            "",
            "   ",
            "DX de K1ABC: 14074.0 G4XYZ",
            "Welcome to the node",
        ] {
            assert!(!looks_like_login_prompt(p), "{p}");
        }
    }
}
