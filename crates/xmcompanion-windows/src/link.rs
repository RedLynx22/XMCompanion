//! MDR session link: one serialized writer + one reader over the RFCOMM channel.
//!
//! The headset answers one command at a time and tells the host which sequence
//! number the next command must use, so commands are queued and each one waits
//! for its ACK (with retries) exactly like the reference implementations do.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use xmcompanion_core::protocol::{
    MdrFrame, DATA_TYPE_ACK, WIRE_END_MARKER, WIRE_ESCAPE_BYTE, WIRE_START_MARKER,
};

use crate::winsock::ControlChannel;

/// Parsed command frame pushed to the application by the reader thread.
pub type FrameReceiver = Receiver<MdrFrame>;

const ACK_TIMEOUT: Duration = Duration::from_millis(700);
const MAX_ATTEMPTS: usize = 3;
const POLL_INTERVAL: Duration = Duration::from_millis(20);
/// Generous upper bound on the bytes accumulated while assembling one MDR frame;
/// exceeding it means the stream is noise, so the reader resyncs instead of growing
/// the buffer without limit.
const MAX_ASSEMBLY_BYTES: usize = 1024;

/// Consecutive commands with no ACK before the link is declared dead.
const MAX_SILENT_COMMANDS: u32 = 3;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Owns the reader/writer threads of an open control channel.
pub struct MdrLink {
    command_tx: Option<Sender<Vec<u8>>>,
    alive: Arc<AtomicBool>,
    last_rx_ms: Arc<AtomicU64>,
    silent_commands: Arc<AtomicU8>,
    reader: Option<JoinHandle<()>>,
    writer: Option<JoinHandle<()>>,
}

impl MdrLink {
    /// Start the session threads. The returned receiver yields decoded frames
    /// (ACK frames are consumed by the link itself).
    pub fn open(channel: ControlChannel) -> (Self, FrameReceiver) {
        let alive = Arc::new(AtomicBool::new(true));
        let seq = Arc::new(AtomicU8::new(0));
        let acked = Arc::new((Mutex::new(false), Condvar::new()));
        let last_rx_ms = Arc::new(AtomicU64::new(now_ms()));
        let silent_commands = Arc::new(AtomicU8::new(0));

        let (command_tx, command_rx): (Sender<Vec<u8>>, Receiver<Vec<u8>>) = mpsc::channel();
        let (frames_tx, frames_rx): (Sender<MdrFrame>, Receiver<MdrFrame>) = mpsc::channel();

        let reader = {
            let channel = channel.clone();
            let alive = alive.clone();
            let seq = seq.clone();
            let acked = acked.clone();
            let last_rx_ms = last_rx_ms.clone();
            let frames_tx = frames_tx.clone();
            std::thread::spawn(move || {
                reader_loop(channel, alive, seq, acked, last_rx_ms, frames_tx)
            })
        };

        let writer = {
            let channel = channel.clone();
            let alive = alive.clone();
            let seq = seq.clone();
            let acked = acked.clone();
            let silent_commands = silent_commands.clone();
            std::thread::spawn(move || {
                writer_loop(channel, command_rx, alive, seq, acked, silent_commands)
            })
        };

        (
            Self {
                command_tx: Some(command_tx),
                alive,
                last_rx_ms,
                silent_commands,
                reader: Some(reader),
                writer: Some(writer),
            },
            frames_rx,
        )
    }

    /// Queue one command payload for delivery.
    pub fn send(&self, payload: &[u8]) -> Result<(), std::io::Error> {
        if !self.alive() {
            return Err(std::io::Error::other("control channel is closed"));
        }
        match &self.command_tx {
            Some(tx) => tx
                .send(payload.to_vec())
                .map_err(|e| std::io::Error::other(e.to_string())),
            None => Err(std::io::Error::other("control channel is closed")),
        }
    }

    pub fn alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
    }

    /// Time since the headset answered anything. A live socket whose device stopped
    /// talking is the failure mode that shows up as "battery never updates" and
    /// "the ANC chip jumps back": the socket stays open, sends succeed into the
    /// stack, and nothing ever comes back.
    pub fn quiet_for(&self) -> Duration {
        let last = self.last_rx_ms.load(Ordering::SeqCst);
        let now = now_ms();
        Duration::from_millis(now.saturating_sub(last))
    }

    /// How many commands in a row went unanswered.
    pub fn silent_commands(&self) -> u8 {
        self.silent_commands.load(Ordering::SeqCst)
    }

    /// Ask both threads to stop. Usable through an `Arc`: the socket closes when the
    /// threads exit and drop their channel clones.
    pub fn stop(&self) {
        self.alive.store(false, Ordering::SeqCst);
    }

    /// Stop both threads, close the channel, and join them for a deterministic
    /// teardown instead of letting the threads outlive the link.
    pub fn shutdown(&mut self) {
        self.alive.store(false, Ordering::SeqCst);
        // Dropping the only command sender closes `command_rx`, which unblocks an
        // idle writer parked in `recv()` so it can observe the stop and exit. The
        // reader leaves its loop promptly (non-blocking poll + alive check); a writer
        // mid-send finishes its bounded retries first, so the joins cannot hang.
        self.command_tx = None;
        if let Some(handle) = self.writer.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.reader.take() {
            let _ = handle.join();
        }
    }
}

fn reader_loop(
    channel: ControlChannel,
    alive: Arc<AtomicBool>,
    seq: Arc<AtomicU8>,
    acked: Arc<(Mutex<bool>, Condvar)>,
    last_rx_ms: Arc<AtomicU64>,
    frames_tx: Sender<MdrFrame>,
) {
    let mut buffer = [0u8; 512];
    let mut current: Vec<u8> = Vec::with_capacity(64);
    let mut in_frame = false;
    let mut escaping = false;

    while alive.load(Ordering::SeqCst) {
        match channel.try_receive(&mut buffer) {
            Ok(0) => {
                std::thread::sleep(POLL_INTERVAL);
                continue;
            }
            Ok(n) => {
                last_rx_ms.store(now_ms(), Ordering::SeqCst);
                for &byte in &buffer[..n] {
                    if escaping {
                        // Byte right after a 0x3D escape is escaped payload, never a
                        // marker; keep it raw so decode_wire unescapes the pair once.
                        current.push(byte);
                        escaping = false;
                        continue;
                    }
                    if byte == WIRE_START_MARKER {
                        current.clear();
                        in_frame = true;
                        continue;
                    }
                    if !in_frame {
                        continue;
                    }
                    if byte == WIRE_END_MARKER {
                        in_frame = false;
                        let mut packet = Vec::with_capacity(current.len() + 2);
                        packet.push(WIRE_START_MARKER);
                        packet.extend_from_slice(&current);
                        packet.push(WIRE_END_MARKER);
                        current.clear();
                        escaping = false;

                        match MdrFrame::decode_wire(&packet) {
                            Ok(frame) => {
                                if frame.start_byte == DATA_TYPE_ACK {
                                    // The headset dictates the sequence for the next command.
                                    seq.store(frame.seq_no, Ordering::SeqCst);
                                    let (flag, cvar) = &*acked;
                                    let mut guard = flag.lock().unwrap();
                                    *guard = true;
                                    cvar.notify_all();
                                } else {
                                    // Data frames must be acknowledged back to the headset.
                                    // XM-Panel answers with `(1 - sq)` (wrapping), not `sq - 1`:
                                    // the headset stops answering further commands otherwise.
                                    let ack = MdrFrame::new_ack(1u8.wrapping_sub(frame.seq_no));
                                    let _ = channel.send(&ack.encode_wire());
                                    if frames_tx.send(frame).is_err() {
                                        alive.store(false, Ordering::SeqCst);
                                        return;
                                    }
                                }
                            }
                            Err(err) => {
                                tracing::warn!(%err, "Dropping malformed MDR frame");
                            }
                        }
                        continue;
                    }
                    if byte == WIRE_ESCAPE_BYTE {
                        // Keep the escape char so decode_wire unescapes the 0x3D pair.
                        current.push(byte);
                        escaping = true;
                        continue;
                    }
                    current.push(byte);
                }
                // Bound the assembly buffer: a stream of noise that never carries an
                // end marker would otherwise grow `current` without limit. Resync if
                // it exceeds a generous maximum so garbage cannot exhaust memory.
                if current.len() > MAX_ASSEMBLY_BYTES {
                    tracing::warn!(
                        "discarding overlong MDR assembly buffer ({} bytes)",
                        current.len()
                    );
                    current.clear();
                    in_frame = false;
                    escaping = false;
                }
            }
            Err(_) => {
                alive.store(false, Ordering::SeqCst);
                let (_, cvar) = &*acked;
                cvar.notify_all();
                return;
            }
        }
    }
}

fn writer_loop(
    channel: ControlChannel,
    command_rx: Receiver<Vec<u8>>,
    alive: Arc<AtomicBool>,
    seq: Arc<AtomicU8>,
    acked: Arc<(Mutex<bool>, Condvar)>,
    silent_commands: Arc<AtomicU8>,
) {
    while let Ok(payload) = command_rx.recv() {
        if !alive.load(Ordering::SeqCst) {
            break;
        }

        let (flag, cvar) = &*acked;
        let mut acked_this_command = false;

        for _ in 0..MAX_ATTEMPTS {
            {
                let mut guard = flag.lock().unwrap();
                *guard = false;
            }

            let frame = MdrFrame::new(seq.load(Ordering::SeqCst), payload.clone());
            if channel.send(&frame.encode_wire()).is_err() {
                break;
            }

            let guard = flag.lock().unwrap();
            let (guard, _timeout) = cvar.wait_timeout(guard, ACK_TIMEOUT).unwrap();
            acked_this_command = *guard;
            drop(guard);
            if acked_this_command {
                break;
            }
            tracing::warn!("MDR command not acknowledged, retrying");
        }

        if acked_this_command {
            silent_commands.store(0, Ordering::SeqCst);
        } else {
            let silent = silent_commands.fetch_add(1, Ordering::SeqCst) + 1;
            tracing::warn!(
                silent,
                "MDR command dropped after {} attempts; {} in a row unanswered",
                MAX_ATTEMPTS,
                silent
            );
            if silent >= MAX_SILENT_COMMANDS as u8 {
                // The device is not answering at all: force the watcher to rebuild
                // the session (fresh socket + handshake) instead of querying forever.
                tracing::warn!("declaring MDR link dead after {silent} unanswered commands");
                alive.store(false, Ordering::SeqCst);
                let (_, cvar) = &*acked;
                cvar.notify_all();
                break;
            }
        }
    }

    alive.store(false, Ordering::SeqCst);
    let (_, cvar) = &*acked;
    cvar.notify_all();
}
