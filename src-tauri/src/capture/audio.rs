//! Phase 5: cross-platform meeting audio capture via `cpal` + Groq Whisper.
//!
//! `cpal::Stream` on Windows is not `Send` (it holds COM objects that are
//! thread-affine), so we can't store one in `tauri::State`. Instead we spawn
//! a dedicated `std::thread` that owns the Stream for its entire lifetime;
//! the recorder communicates with that thread via channels.

use std::io::Cursor;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use anyhow::{anyhow, Context};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::SampleFormat;
use hound::{SampleFormat as WavSample, WavSpec, WavWriter};
use serde::Serialize;

use super::transcription::GroqTranscriber;

/// Diagnostic info about the system's default audio input device.
#[derive(Serialize)]
pub struct AudioDeviceInfo {
    pub host: String,
    pub device_name: Option<String>,
    pub sample_rate: Option<u32>,
    pub channels: Option<u16>,
    pub sample_format: Option<String>,
    pub error: Option<String>,
}

/// Probe the default input device. Used by the Settings UI to diagnose
/// "nothing is recording" issues without needing to actually start a stream.
pub fn probe_default_input() -> AudioDeviceInfo {
    let host = cpal::default_host();
    let host_name = host.id().name().to_string();

    let device = match host.default_input_device() {
        Some(d) => d,
        None => {
            return AudioDeviceInfo {
                host: host_name,
                device_name: None,
                sample_rate: None,
                channels: None,
                sample_format: None,
                error: Some("no default input device".to_string()),
            };
        }
    };
    let device_name = device.name().ok();

    match device.default_input_config() {
        Ok(cfg) => AudioDeviceInfo {
            host: host_name,
            device_name,
            sample_rate: Some(cfg.sample_rate().0),
            channels: Some(cfg.channels()),
            sample_format: Some(format!("{:?}", cfg.sample_format())),
            error: None,
        },
        Err(e) => AudioDeviceInfo {
            host: host_name,
            device_name,
            sample_rate: None,
            channels: None,
            sample_format: None,
            error: Some(format!("default_input_config: {e}")),
        },
    }
}

/// Groq's `audio/transcriptions` endpoint accepts files up to ~25 MB.
/// Stay under that cap; longer meetings need chunking (TODO).
const MAX_WAV_BYTES: usize = 24 * 1024 * 1024;

pub struct AudioRecorder {
    state: Mutex<Option<RecordingState>>,
    transcriber: GroqTranscriber,
}

struct RecordingState {
    meeting_id: String,
    samples: Arc<Mutex<Vec<i16>>>,
    sample_rate: u32,
    num_channels: u16,
    /// Send `()` (or drop) to signal the audio thread to stop.
    stop_tx: Sender<()>,
    /// Joined on `stop()` to ensure the cpal stream is fully torn down.
    thread: JoinHandle<()>,
}

impl AudioRecorder {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(None),
            transcriber: GroqTranscriber::from_env(),
        }
    }

    pub fn is_recording(&self) -> bool {
        self.state.lock().unwrap().is_some()
    }

    /// Start capturing the default input device. Returns once the cpal
    /// stream is up and running (or surfaces the error from the audio
    /// thread).
    pub async fn start(&self, meeting_id: &str) -> anyhow::Result<()> {
        {
            let g = self.state.lock().unwrap();
            if g.is_some() {
                return Err(anyhow!("already recording"));
            }
        }

        let samples: Arc<Mutex<Vec<i16>>> = Arc::new(Mutex::new(Vec::new()));
        let samples_for_thread = Arc::clone(&samples);

        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let (init_tx, init_rx) = mpsc::channel::<anyhow::Result<AudioInfo>>();

        let thread = std::thread::Builder::new()
            .name("littlebird-audio".to_string())
            .spawn(move || {
                run_audio_thread(samples_for_thread, stop_rx, init_tx);
            })
            .context("failed to spawn audio thread")?;

        // Wait for the audio thread to either succeed at opening the stream
        // or report the error. If we error here, the thread already exited.
        let info = init_rx
            .recv()
            .map_err(|_| anyhow!("audio thread terminated before reporting init"))??;

        let mut g = self.state.lock().unwrap();
        *g = Some(RecordingState {
            meeting_id: meeting_id.to_string(),
            samples,
            sample_rate: info.sample_rate,
            num_channels: info.num_channels,
            stop_tx,
            thread,
        });
        Ok(())
    }

    /// Stop capturing, encode the buffer as WAV, and transcribe via Groq Whisper.
    /// Returns the transcript text. Caller is responsible for storing it on the
    /// meeting row + indexing as a memory.
    pub async fn stop(&self) -> anyhow::Result<String> {
        let state = {
            let mut g = self.state.lock().unwrap();
            g.take().ok_or_else(|| anyhow!("not recording"))?
        };

        // Signal the audio thread and wait for it to actually exit. The
        // thread drops the cpal::Stream as part of its teardown, which stops
        // capture.
        let _ = state.stop_tx.send(());
        let _ = state.thread.join();

        let samples: Vec<i16> = std::mem::take(&mut *state.samples.lock().unwrap());
        if samples.is_empty() {
            return Ok(String::new());
        }

        let wav = encode_wav(&samples, state.sample_rate, state.num_channels)?;
        if wav.len() > MAX_WAV_BYTES {
            return Err(anyhow!(
                "recording too long: {} MB exceeds Groq Whisper {} MB limit. \
                 Consider shorter meetings; chunked transcription is on the TODO list.",
                wav.len() / 1024 / 1024,
                MAX_WAV_BYTES / 1024 / 1024
            ));
        }

        if !self.transcriber.is_configured() {
            return Err(anyhow!(
                "GROQ_API_KEY not set; audio captured but cannot transcribe"
            ));
        }

        let filename = format!("{}.wav", state.meeting_id);
        let transcript = self.transcriber.transcribe_wav(wav, &filename).await?;
        Ok(transcript)
    }
}

impl Default for AudioRecorder {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy)]
struct AudioInfo {
    sample_rate: u32,
    num_channels: u16,
}

/// Body of the dedicated audio thread. Opens the device, runs the stream,
/// and waits for a stop signal. The cpal::Stream is owned entirely by this
/// thread and dropped here.
fn run_audio_thread(
    samples: Arc<Mutex<Vec<i16>>>,
    stop_rx: Receiver<()>,
    init_tx: Sender<anyhow::Result<AudioInfo>>,
) {
    let result = (|| -> anyhow::Result<(cpal::Stream, AudioInfo)> {
        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or_else(|| anyhow!("no default input audio device available"))?;
        let supported = device
            .default_input_config()
            .context("no default input config available")?;
        let sample_rate = supported.sample_rate().0;
        let num_channels = supported.channels();
        let format = supported.sample_format();
        let cfg: cpal::StreamConfig = supported.into();

        let buf = Arc::clone(&samples);
        let err_fn = |err| eprintln!("[audio] stream error: {err}");

        let stream = match format {
            SampleFormat::F32 => device.build_input_stream(
                &cfg,
                move |data: &[f32], _| {
                    let mut g = buf.lock().unwrap();
                    g.extend(
                        data.iter()
                            .map(|s| (s.clamp(-1.0, 1.0) * 32767.0) as i16),
                    );
                },
                err_fn,
                None,
            ),
            SampleFormat::F64 => device.build_input_stream(
                &cfg,
                move |data: &[f64], _| {
                    let mut g = buf.lock().unwrap();
                    g.extend(
                        data.iter()
                            .map(|s| (s.clamp(-1.0, 1.0) * 32767.0) as i16),
                    );
                },
                err_fn,
                None,
            ),
            SampleFormat::I16 => device.build_input_stream(
                &cfg,
                move |data: &[i16], _| {
                    let mut g = buf.lock().unwrap();
                    g.extend_from_slice(data);
                },
                err_fn,
                None,
            ),
            SampleFormat::I32 => device.build_input_stream(
                &cfg,
                move |data: &[i32], _| {
                    let mut g = buf.lock().unwrap();
                    g.extend(data.iter().map(|&s| (s >> 16) as i16));
                },
                err_fn,
                None,
            ),
            SampleFormat::I8 => device.build_input_stream(
                &cfg,
                move |data: &[i8], _| {
                    let mut g = buf.lock().unwrap();
                    g.extend(data.iter().map(|&s| (s as i16) << 8));
                },
                err_fn,
                None,
            ),
            SampleFormat::U16 => device.build_input_stream(
                &cfg,
                move |data: &[u16], _| {
                    let mut g = buf.lock().unwrap();
                    g.extend(data.iter().map(|&s| (s as i32 - 32768) as i16));
                },
                err_fn,
                None,
            ),
            SampleFormat::U8 => device.build_input_stream(
                &cfg,
                move |data: &[u8], _| {
                    let mut g = buf.lock().unwrap();
                    g.extend(data.iter().map(|&s| (s as i16 - 128) << 8));
                },
                err_fn,
                None,
            ),
            other => return Err(anyhow!("unsupported audio sample format: {other:?}")),
        }
        .context("failed to build cpal input stream")?;

        stream.play().context("failed to start audio stream")?;
        Ok((
            stream,
            AudioInfo {
                sample_rate,
                num_channels,
            },
        ))
    })();

    match result {
        Ok((stream, info)) => {
            // Report success to the main thread.
            let _ = init_tx.send(Ok(info));
            // Park until told to stop. Disconnection of the sender also wakes us.
            let _ = stop_rx.recv();
            // `stream` is dropped here, which stops the cpal callback thread.
            drop(stream);
        }
        Err(e) => {
            let _ = init_tx.send(Err(e));
        }
    }
}

fn encode_wav(samples: &[i16], sample_rate: u32, channels: u16) -> anyhow::Result<Vec<u8>> {
    let spec = WavSpec {
        channels,
        sample_rate,
        bits_per_sample: 16,
        sample_format: WavSample::Int,
    };
    let mut buf = Cursor::new(Vec::<u8>::new());
    {
        let mut writer = WavWriter::new(&mut buf, spec).context("WavWriter::new")?;
        for &s in samples {
            writer.write_sample(s).context("WavWriter::write_sample")?;
        }
        writer.finalize().context("WavWriter::finalize")?;
    }
    Ok(buf.into_inner())
}
