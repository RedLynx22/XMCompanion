//! Shared byte-stuffing frame assembler for MDR wire traffic.
//!
//! Call sites (the CLI traffic monitor and the Windows link reader) scan raw
//! socket bytes for the MDR wire markers, collect the escaped body of each
//! frame and hand the reassembled packet to `MdrFrame::decode_wire`. Keeping
//! that scan in one small state machine prevents the framing semantics from
//! drifting between call sites (the double-unescape bug once lived in two
//! copies of this loop).

use crate::protocol::{WIRE_END_MARKER, WIRE_ESCAPE_BYTE, WIRE_START_MARKER};

/// Generous upper bound on the bytes accumulated while assembling one MDR
/// frame; exceeding it means the stream is noise, so the assembler resyncs
/// instead of growing the buffer without limit.
const MAX_ASSEMBLY_BYTES: usize = 1024;

/// Incremental state machine that reassembles byte-stuffed MDR wire frames
/// (`0x3E` start, `0x3C` end, `0x3D` escape) from a raw socket byte stream.
///
/// Feed bytes with [`FrameAssembler::push`]; whenever a byte completed a
/// frame, `push` returns the reassembled packet (markers included), ready for
/// `MdrFrame::decode_wire`. Bytes are collected raw and still escaped: a byte
/// right after a `0x3D` escape is payload, never a marker, and the escape pair
/// is kept verbatim so `decode_wire` unescapes exactly once.
pub struct FrameAssembler {
    /// Raw (still escaped) bytes of the frame currently being assembled.
    buffer: Vec<u8>,
    /// True between a start marker and the matching end marker.
    in_frame: bool,
    /// True right after a `0x3D` escape byte; the next byte is payload.
    escaping: bool,
    /// How many times the buffer was dropped as overlong noise so far.
    overlong_resyncs: u64,
}

impl Default for FrameAssembler {
    fn default() -> Self {
        Self {
            buffer: Vec::with_capacity(64),
            in_frame: false,
            escaping: false,
            overlong_resyncs: 0,
        }
    }
}

impl FrameAssembler {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed one raw socket byte. Returns the reassembled wire packet
    /// (`[0x3E] .. [0x3C]`) when this byte completed a frame, otherwise `None`.
    pub fn push(&mut self, byte: u8) -> Option<Vec<u8>> {
        if self.escaping {
            // Byte right after a 0x3D escape is escaped payload, never a
            // marker; keep it raw so decode_wire unescapes the pair once.
            self.buffer.push(byte);
            self.escaping = false;
            self.resync_if_overlong();
            return None;
        }
        if byte == WIRE_START_MARKER {
            // A new start marker resyncs: drop any partial frame before it.
            self.buffer.clear();
            self.in_frame = true;
            return None;
        }
        if !self.in_frame {
            return None;
        }
        if byte == WIRE_END_MARKER {
            self.in_frame = false;
            let mut packet = Vec::with_capacity(self.buffer.len() + 2);
            packet.push(WIRE_START_MARKER);
            packet.extend_from_slice(&self.buffer);
            packet.push(WIRE_END_MARKER);
            self.buffer.clear();
            self.escaping = false;
            return Some(packet);
        }
        if byte == WIRE_ESCAPE_BYTE {
            // Keep the escape char so decode_wire unescapes the 0x3D pair.
            self.buffer.push(byte);
            self.escaping = true;
        } else {
            self.buffer.push(byte);
        }
        self.resync_if_overlong();
        None
    }

    /// How many times the assembly buffer was dropped as overlong noise.
    /// Callers can watch this counter to log resync events without poking
    /// into the assembler internals.
    pub fn overlong_resyncs(&self) -> u64 {
        self.overlong_resyncs
    }

    /// Bound the assembly buffer: a stream of noise that never carries an end
    /// marker would otherwise grow it without limit. Resync when it exceeds a
    /// generous maximum so garbage cannot exhaust memory.
    fn resync_if_overlong(&mut self) {
        if self.buffer.len() > MAX_ASSEMBLY_BYTES {
            self.buffer.clear();
            self.in_frame = false;
            self.escaping = false;
            self.overlong_resyncs += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::MdrFrame;

    /// Feed every byte of `bytes` and collect the completed packets.
    fn feed_all(asm: &mut FrameAssembler, bytes: &[u8]) -> Vec<Vec<u8>> {
        bytes.iter().filter_map(|&b| asm.push(b)).collect()
    }

    #[test]
    fn assembles_a_clean_frame() {
        let frame = MdrFrame::new(3, vec![0x11, 0x02, 0x58, 0x00]);
        let wire = frame.encode_wire();
        let mut asm = FrameAssembler::new();
        let packets = feed_all(&mut asm, &wire);
        assert_eq!(packets, vec![wire]);
        let decoded = MdrFrame::decode_wire(&packets[0]).expect("clean frame must decode");
        assert_eq!(decoded.seq_no, 3);
        assert_eq!(decoded.payload, vec![0x11, 0x02, 0x58, 0x00]);
    }

    #[test]
    fn keeps_reserved_bytes_in_the_payload_verbatim() {
        // Payload carrying every reserved marker (0x3C, 0x3D, 0x3E): the scan
        // must keep the escaped stream verbatim so decode_wire unescapes once.
        let payload = vec![0x68, 0x02, 0x3C, 0x3D, 0x3E, 0x10];
        let frame = MdrFrame::new(7, payload.clone());
        let wire = frame.encode_wire();
        let mut asm = FrameAssembler::new();
        let packets = feed_all(&mut asm, &wire);
        assert_eq!(packets, vec![wire]);
        let decoded = MdrFrame::decode_wire(&packets[0]).expect("escaped frame must decode");
        assert_eq!(decoded.payload, payload);
    }

    #[test]
    fn byte_right_after_an_escape_is_payload_never_a_marker() {
        let mut asm = FrameAssembler::new();
        assert!(asm.push(WIRE_START_MARKER).is_none());
        assert!(asm.push(WIRE_ESCAPE_BYTE).is_none());
        // The 0x3C directly after the escape is swallowed as payload and must
        // NOT terminate the frame.
        assert!(asm.push(WIRE_END_MARKER).is_none());
        let packet = asm
            .push(WIRE_END_MARKER)
            .expect("the frame completes on the next end marker");
        assert_eq!(
            packet,
            vec![
                WIRE_START_MARKER,
                WIRE_ESCAPE_BYTE,
                WIRE_END_MARKER,
                WIRE_END_MARKER
            ]
        );
    }

    #[test]
    fn assembles_frames_split_across_reads() {
        let payload = vec![0x01, 0x3D, 0x02];
        let wire = MdrFrame::new(9, payload.clone()).encode_wire();

        // Worst case: one byte per socket read.
        let mut asm = FrameAssembler::new();
        let mut packets = Vec::new();
        for &byte in &wire {
            if let Some(packet) = asm.push(byte) {
                packets.push(packet);
            }
        }
        assert_eq!(packets, vec![wire.clone()]);
        let decoded = MdrFrame::decode_wire(&packets[0]).expect("split frame must decode");
        assert_eq!(decoded.payload, payload);

        // Split right between an escape byte and its paired byte.
        let escape_pos = wire
            .iter()
            .position(|&b| b == WIRE_ESCAPE_BYTE)
            .expect("payload 0x3D must appear escaped on the wire");
        let mut asm = FrameAssembler::new();
        let mut packets = feed_all(&mut asm, &wire[..=escape_pos]);
        packets.extend(feed_all(&mut asm, &wire[escape_pos + 1..]));
        assert_eq!(packets, vec![wire]);
    }

    #[test]
    fn resyncs_after_an_overlong_assembly_buffer() {
        let mut asm = FrameAssembler::new();
        // Open a frame and flood it with noise that never carries an end
        // marker: the buffer must be dropped instead of growing without limit.
        assert!(asm.push(WIRE_START_MARKER).is_none());
        for _ in 0..=MAX_ASSEMBLY_BYTES {
            assert!(asm.push(0x41).is_none());
        }
        assert!(asm.buffer.is_empty(), "overlong buffer must be cleared");
        assert!(!asm.in_frame, "assembler must have resynced");
        assert_eq!(asm.overlong_resyncs(), 1, "resync must be counted once");
        // After the resync a normal frame still assembles correctly.
        let wire = MdrFrame::new(4, vec![0xAA]).encode_wire();
        let packets = feed_all(&mut asm, &wire);
        assert_eq!(packets, vec![wire]);
    }
}
