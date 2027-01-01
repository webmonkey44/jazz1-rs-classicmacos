//! Sound: not yet. The SB output is dropped so it does not pile up.
//! Next: a Sound Manager channel fed with bufferCmd, double buffered.
use baseline::machine::Machine;

pub struct Sound;

impl Sound {
    pub fn new() -> Sound {
        Sound
    }
    pub fn push(&mut self, m: &mut Machine) {
        m.hw.sb.out.clear();
        m.hw.speaker.out.clear();
        if let Some(g) = m.hw.gus.as_mut() {
            g.out.clear();
        }
    }
}
