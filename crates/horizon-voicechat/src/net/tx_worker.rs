//! Background microphone capture -> DSP -> Opus -> `MicPacket` UDP transmitter.

use std::{
    collections::VecDeque,
    net::UdpSocket,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU32, AtomicU64, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use horizon_hooks::voice::{VoiceAudioFrame, VoiceSpace};
use rusty_opus::Application;

use super::udp_worker::{ConnectionPhase, UdpWorkerState, push_output_frame};
use crate::{
    FRAME_SAMPLES, SAMPLE_RATE,
    audio::{
        capture::MicCapture,
        codec::{DEFAULT_BITRATE_BPS, MAX_PACKET_BYTES, VoiceEncoder},
        dsp::{VoiceConfig, VoiceMode, VoiceProcessor},
    },
    protocol::{
        VoiceCodec, VoiceSecret,
        udp::{MAX_MIC_PACKET_BYTES, MicPacket, UdpPacket, encode_client_packet},
    },
};

const POLL_SLEEP: Duration = Duration::from_millis(5);
const LOCAL_TEST_CHANNEL_ID: u128 = u128::from_be_bytes(*b"horizon_mic_test");

/// Lock-free runtime microphone controls updated by UI/keybinds and read by the TX thread.
pub struct MicControls {
    pub disabled: AtomicBool,
    pub muted: AtomicBool,
    pub whispering: AtomicBool,
    pub ptt_held: AtomicBool,
    /// 0 = VoiceActivation, 1 = PushToTalk.
    pub mode: AtomicU8,
    pub denoise: AtomicBool,
    /// VAD threshold stored as `dB * 10` (default `-450` = `-45.0 dBFS`).
    pub vad_threshold_db_x10: AtomicI32,
    /// Linear microphone multiplier stored as `gain * 100` (default `100` = `1.0x`).
    pub mic_gain_x100: AtomicU32,
    /// Linear master output multiplier stored as `volume * 100` (default `100` = `1.0x`).
    pub master_volume_x100: AtomicU32,
    /// Enables local microphone test loopback playback without transmitting over UDP.
    pub mic_test: AtomicBool,
    /// Output signal indicator (`true` while actively transmitting frames).
    pub transmitting: AtomicBool,
    /// Latest processed mic level stored as `dBFS * 10`.
    pub last_db_x10: AtomicI32,
    /// Monotonic counter bumped whenever [`desired_device`] changes.
    pub device_revision: AtomicU64,
    desired_device: Mutex<Option<String>>,
    capture_error: Mutex<Option<String>>,
}

impl Default for MicControls {
    fn default() -> Self {
        Self::new()
    }
}

impl MicControls {
    pub const fn new() -> Self {
        Self {
            disabled: AtomicBool::new(false),
            muted: AtomicBool::new(false),
            whispering: AtomicBool::new(false),
            ptt_held: AtomicBool::new(false),
            mode: AtomicU8::new(0),
            denoise: AtomicBool::new(true),
            vad_threshold_db_x10: AtomicI32::new(-450),
            mic_gain_x100: AtomicU32::new(100),
            master_volume_x100: AtomicU32::new(100),
            mic_test: AtomicBool::new(false),
            transmitting: AtomicBool::new(false),
            last_db_x10: AtomicI32::new(-1270),
            device_revision: AtomicU64::new(0),
            desired_device: Mutex::new(None),
            capture_error: Mutex::new(None),
        }
    }

    pub fn master_volume(&self) -> f32 {
        (self.master_volume_x100.load(Ordering::Acquire) as f32 / 100.0).clamp(0.0, 2.0)
    }

    pub fn set_capture_error(&self, err: Option<String>) {
        *self.capture_error.lock().unwrap_or_else(|e| e.into_inner()) = err;
    }

    pub fn capture_error(&self) -> Option<String> {
        self.capture_error
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn set_desired_device(&self, dev: Option<String>) {
        let mut guard = self
            .desired_device
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if *guard != dev {
            *guard = dev;
            self.device_revision.fetch_add(1, Ordering::Release);
        }
    }

    pub fn desired_device(&self) -> Option<String> {
        self.desired_device
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn last_db(&self) -> f32 {
        self.last_db_x10.load(Ordering::Acquire) as f32 / 10.0
    }

    pub fn voice_mode(&self) -> VoiceMode {
        if self.mode.load(Ordering::Acquire) == 1 {
            VoiceMode::PushToTalk
        } else {
            VoiceMode::VoiceActivation
        }
    }

    pub fn dsp_config(&self) -> VoiceConfig {
        let vad =
            (self.vad_threshold_db_x10.load(Ordering::Acquire) as f32 / 10.0).clamp(-127.0, 0.0);
        let gain = (self.mic_gain_x100.load(Ordering::Acquire) as f32 / 100.0).clamp(0.0, 4.0);
        VoiceConfig {
            mic_gain: gain,
            denoise_enabled: self.denoise.load(Ordering::Acquire),
            vad_threshold_db: vad,
            vad_hold_frames: crate::audio::dsp::DEFAULT_VAD_HOLD_FRAMES,
        }
    }
}

/// Owns the microphone TX background thread; dropping signals stop and joins it.
pub struct MicTxWorker {
    stop: Arc<AtomicBool>,
    controls: Arc<MicControls>,
    handle: Option<JoinHandle<()>>,
}

impl MicTxWorker {
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        socket: UdpSocket,
        player_uuid: u128,
        secret: VoiceSecret,
        codec: VoiceCodec,
        mtu_size: i32,
        udp_state: Arc<UdpWorkerState>,
        controls: Arc<MicControls>,
        audio_out: Arc<Mutex<VecDeque<VoiceAudioFrame>>>,
        stop: Arc<AtomicBool>,
    ) -> Result<Self, String> {
        let stop_thread = Arc::clone(&stop);
        let controls_thread = Arc::clone(&controls);
        let handle = thread::Builder::new()
            .name("horizon-voice-tx".into())
            .spawn(move || {
                run_tx_loop(
                    socket,
                    player_uuid,
                    secret,
                    codec,
                    mtu_size,
                    udp_state,
                    controls_thread,
                    audio_out,
                    stop_thread,
                )
            })
            .map_err(|e| format!("failed to spawn voice TX thread: {e}"))?;

        Ok(Self {
            stop,
            controls,
            handle: Some(handle),
        })
    }
}

impl Drop for MicTxWorker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.controls.transmitting.store(false, Ordering::Release);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

/// Standalone local microphone loopback worker used when no UDP session owns capture.
pub struct MicTestWorker {
    stop: Arc<AtomicBool>,
    controls: Arc<MicControls>,
    handle: Option<JoinHandle<()>>,
}

impl MicTestWorker {
    pub fn start(
        controls: Arc<MicControls>,
        audio_out: Arc<Mutex<VecDeque<VoiceAudioFrame>>>,
    ) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = Arc::clone(&stop);
        let controls_thread = Arc::clone(&controls);
        let handle = thread::Builder::new()
            .name("horizon-voice-test".into())
            .spawn(move || run_test_loop(controls_thread, audio_out, stop_thread))
            .map_err(|e| format!("failed to spawn voice mic test thread: {e}"))?;

        Ok(Self {
            stop,
            controls,
            handle: Some(handle),
        })
    }

    pub fn signal_stop(&self) {
        self.stop.store(true, Ordering::Release);
    }
}

impl Drop for MicTestWorker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.controls.transmitting.store(false, Ordering::Release);
        self.controls.last_db_x10.store(-1270, Ordering::Release);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn map_opus_application(codec: VoiceCodec) -> Application {
    match codec {
        VoiceCodec::Voip => Application::Voip,
        VoiceCodec::Audio => Application::Audio,
        VoiceCodec::RestrictedLowDelay => Application::RestrictedLowDelay,
    }
}

enum FrameTarget<'a> {
    Udp {
        socket: &'a UdpSocket,
        player_uuid: u128,
        secret: &'a VoiceSecret,
        encoder: &'a mut VoiceEncoder,
        max_opus_len: usize,
        opus_buf: &'a mut [u8; MAX_PACKET_BYTES],
        sequence_number: &'a mut i64,
        was_transmitting: &'a mut bool,
    },
    LoopbackOnly,
}

fn send_flush_packet(
    socket: &UdpSocket,
    player_uuid: u128,
    secret: &VoiceSecret,
    sequence_number: &mut i64,
    was_transmitting: &mut bool,
) {
    if !*was_transmitting {
        return;
    }
    // End-of-transmission marker matching SVC MicThread.java.
    let flush = UdpPacket::Mic(MicPacket {
        data: Vec::new(),
        sequence_number: *sequence_number,
        whispering: false,
    });
    if let Ok(datagram) = encode_client_packet(player_uuid, secret, &flush) {
        let _ = socket.send(&datagram);
    }
    *sequence_number += 1;
    *was_transmitting = false;
}

fn push_loopback_frame(
    audio_out: &Arc<Mutex<VecDeque<VoiceAudioFrame>>>,
    samples: &[f32; FRAME_SAMPLES],
    gain: f32,
) {
    push_output_frame(
        audio_out,
        VoiceAudioFrame {
            channel_id: LOCAL_TEST_CHANNEL_ID,
            sender_uuid: LOCAL_TEST_CHANNEL_ID,
            samples: samples.to_vec(),
            rate: SAMPLE_RATE,
            space: VoiceSpace::Centered,
            gain,
        },
    );
}

fn process_capture_step(
    capture: &mut Option<MicCapture>,
    active_rev: &mut u64,
    processor: &mut VoiceProcessor,
    controls: &MicControls,
    audio_out: &Arc<Mutex<VecDeque<VoiceAudioFrame>>>,
    mut target: FrameTarget<'_>,
) {
    let desired_rev = controls.device_revision.load(Ordering::Acquire);
    if desired_rev != *active_rev {
        *active_rev = desired_rev;
        *capture = open_capture(controls);
    }

    let Some(cap) = capture.as_mut() else {
        controls.last_db_x10.store(-1270, Ordering::Release);
        controls.transmitting.store(false, Ordering::Release);
        thread::sleep(Duration::from_millis(50));
        return;
    };

    processor.set_config(controls.dsp_config());
    let mode = controls.voice_mode();
    let ptt_held = controls.ptt_held.load(Ordering::Acquire);
    let disabled_or_muted =
        controls.disabled.load(Ordering::Acquire) || controls.muted.load(Ordering::Acquire);
    let whispering = controls.whispering.load(Ordering::Acquire);
    let mic_test = controls.mic_test.load(Ordering::Acquire);

    if mic_test
        && let FrameTarget::Udp {
            socket,
            player_uuid,
            secret,
            sequence_number,
            was_transmitting,
            ..
        } = &mut target
    {
        send_flush_packet(
            socket,
            *player_uuid,
            secret,
            sequence_number,
            was_transmitting,
        );
    }

    cap.drain_frames(|frame: &[f32; FRAME_SAMPLES]| {
        let processed = processor.process(frame, mode, ptt_held, disabled_or_muted);
        controls.last_db_x10.store(
            (processed.level_db * 10.0).round() as i32,
            Ordering::Release,
        );
        if mic_test || matches!(target, FrameTarget::LoopbackOnly) {
            if processed.should_transmit {
                push_loopback_frame(audio_out, &processed.samples, controls.master_volume());
                controls.transmitting.store(true, Ordering::Release);
            } else {
                controls.transmitting.store(false, Ordering::Release);
            }
            return;
        }
        if let FrameTarget::Udp {
            socket,
            player_uuid,
            secret,
            encoder,
            max_opus_len,
            opus_buf,
            sequence_number,
            was_transmitting,
        } = &mut target
        {
            if processed.should_transmit {
                match encoder.encode(&processed.samples, *opus_buf) {
                    Ok(len) if len > 0 && len <= *max_opus_len => {
                        let pkt = UdpPacket::Mic(MicPacket {
                            data: opus_buf[..len].to_vec(),
                            sequence_number: **sequence_number,
                            whispering,
                        });
                        if let Ok(datagram) = encode_client_packet(*player_uuid, secret, &pkt) {
                            let _ = socket.send(&datagram);
                        }
                        **sequence_number += 1;
                        **was_transmitting = true;
                        controls.transmitting.store(true, Ordering::Release);
                    }
                    Ok(len) if len > *max_opus_len => {
                        log::debug!(
                            "Dropping oversized Opus mic frame ({len} > {})",
                            *max_opus_len
                        );
                    }
                    Ok(_) => {}
                    Err(err) => {
                        log::debug!("Opus mic encode failed: {err}");
                    }
                }
            } else if **was_transmitting {
                send_flush_packet(
                    socket,
                    *player_uuid,
                    secret,
                    sequence_number,
                    was_transmitting,
                );
                controls.transmitting.store(false, Ordering::Release);
            }
        }
    });

    thread::sleep(POLL_SLEEP);
}

#[allow(clippy::too_many_arguments)]
fn run_tx_loop(
    socket: UdpSocket,
    player_uuid: u128,
    secret: VoiceSecret,
    codec: VoiceCodec,
    mtu_size: i32,
    udp_state: Arc<UdpWorkerState>,
    controls: Arc<MicControls>,
    audio_out: Arc<Mutex<VecDeque<VoiceAudioFrame>>>,
    stop: Arc<AtomicBool>,
) {
    let mut encoder =
        match VoiceEncoder::with_application(DEFAULT_BITRATE_BPS, map_opus_application(codec)) {
            Ok(enc) => enc,
            Err(err) => {
                log::warn!("Failed to initialize Opus encoder: {err}");
                return;
            }
        };

    let mut active_rev = controls.device_revision.load(Ordering::Acquire);
    let mut capture: Option<MicCapture> = None;

    let max_opus_len = usize::try_from(mtu_size)
        .unwrap_or(MAX_MIC_PACKET_BYTES)
        .clamp(64, MAX_MIC_PACKET_BYTES);
    let mut processor = VoiceProcessor::new(controls.dsp_config());
    let mut opus_buf = [0u8; MAX_PACKET_BYTES];
    let mut sequence_number: i64 = 0;
    let mut was_transmitting = false;

    while !stop.load(Ordering::Acquire) {
        let phase = udp_state.phase();
        if matches!(phase, ConnectionPhase::TimedOut | ConnectionPhase::Stopped)
            && !controls.mic_test.load(Ordering::Acquire)
        {
            if matches!(phase, ConnectionPhase::Stopped) {
                break;
            }
            capture = None;
            controls.transmitting.store(false, Ordering::Release);
            controls.last_db_x10.store(-1270, Ordering::Release);
            thread::sleep(Duration::from_millis(25));
            continue;
        }

        if phase != ConnectionPhase::Connected && !controls.mic_test.load(Ordering::Acquire) {
            capture = None;
            controls.transmitting.store(false, Ordering::Release);
            controls.last_db_x10.store(-1270, Ordering::Release);
            thread::sleep(Duration::from_millis(20));
            continue;
        }

        if capture.is_none() {
            active_rev = controls.device_revision.load(Ordering::Acquire);
            capture = open_capture(&controls);
        }

        let target = if phase == ConnectionPhase::Connected {
            FrameTarget::Udp {
                socket: &socket,
                player_uuid,
                secret: &secret,
                encoder: &mut encoder,
                max_opus_len,
                opus_buf: &mut opus_buf,
                sequence_number: &mut sequence_number,
                was_transmitting: &mut was_transmitting,
            }
        } else {
            FrameTarget::LoopbackOnly
        };

        process_capture_step(
            &mut capture,
            &mut active_rev,
            &mut processor,
            &controls,
            &audio_out,
            target,
        );
    }

    controls.transmitting.store(false, Ordering::Release);
    controls.last_db_x10.store(-1270, Ordering::Release);
}

fn run_test_loop(
    controls: Arc<MicControls>,
    audio_out: Arc<Mutex<VecDeque<VoiceAudioFrame>>>,
    stop: Arc<AtomicBool>,
) {
    let mut active_rev = controls.device_revision.load(Ordering::Acquire);
    let mut capture = open_capture(&controls);
    let mut processor = VoiceProcessor::new(controls.dsp_config());

    while !stop.load(Ordering::Acquire) {
        process_capture_step(
            &mut capture,
            &mut active_rev,
            &mut processor,
            &controls,
            &audio_out,
            FrameTarget::LoopbackOnly,
        );
    }

    controls.transmitting.store(false, Ordering::Release);
    controls.last_db_x10.store(-1270, Ordering::Release);
}

fn open_capture(controls: &MicControls) -> Option<MicCapture> {
    match MicCapture::start(controls.desired_device().as_deref()) {
        Ok(cap) => {
            controls.set_capture_error(None);
            log::info!(
                "Voice microphone ready: {} ({} Hz, {} ch)",
                cap.device_name(),
                cap.input_sample_rate(),
                cap.input_channels()
            );
            Some(cap)
        }
        Err(err) => {
            let msg = err.to_string();
            controls.set_capture_error(Some(msg));
            log::warn!("No microphone input available (receive-only mode): {err}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_loopback_frame_queues_centered_frame_with_master_volume() {
        let out = Arc::new(Mutex::new(VecDeque::new()));
        let samples = [0.25f32; FRAME_SAMPLES];
        push_loopback_frame(&out, &samples, 1.5);
        let q = out.lock().unwrap();
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].channel_id, LOCAL_TEST_CHANNEL_ID);
        assert_eq!(q[0].space, VoiceSpace::Centered);
        assert_eq!(q[0].rate, SAMPLE_RATE);
        assert!((q[0].gain - 1.5).abs() < 1e-6);
    }
}
