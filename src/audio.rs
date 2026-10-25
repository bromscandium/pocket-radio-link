use std::collections::VecDeque;
use std::f32::consts::PI;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

pub static IN_PEAK: AtomicU32 = AtomicU32::new(0);
pub static GAME_PEAK: AtomicU32 = AtomicU32::new(0);

pub fn peak(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Ordering::Relaxed))
}

fn store_peak(a: &AtomicU32, data: &[f32]) {
    let p = data.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    a.store(p.to_bits(), Ordering::Relaxed);
}

fn monitor(device: &cpal::Device) -> Result<cpal::Stream, String> {
    let cfg = device.default_input_config().map_err(|e| e.to_string())?;
    let err = |e| log::warn!("monitor stream: {e}");
    let stream = match cfg.sample_format() {
        cpal::SampleFormat::F32 => device
            .build_input_stream(cfg.into(), move |d: &[f32], _| store_peak(&GAME_PEAK, d), err, None)
            .map_err(|e| e.to_string())?,
        cpal::SampleFormat::I16 => device
            .build_input_stream(
                cfg.into(),
                move |d: &[i16], _| {
                    let p = d.iter().fold(0i32, |m, s| m.max((*s as i32).abs())) as f32 / i16::MAX as f32;
                    GAME_PEAK.store(p.to_bits(), Ordering::Relaxed);
                },
                err,
                None,
            )
            .map_err(|e| e.to_string())?,
        other => return Err(format!("unsupported monitor format {other:?}")),
    };
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::settings::Settings;

#[derive(Debug, Clone, Default)]
pub struct AudioState {
    pub running: bool,
    pub from: String,
    pub to: String,
    pub error: String,
}

#[derive(Clone, Copy, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn new(kind: u8, freq: f32, q: f32, gain_db: f32, rate: f32) -> Self {
        let w = 2.0 * PI * freq / rate;
        let (sn, cs) = w.sin_cos();
        let alpha = sn / (2.0 * q);
        let a = 10f32.powf(gain_db / 40.0);
        let (b0, b1, b2, a0, a1, a2) = match kind {
            0 => ((1.0 + cs) / 2.0, -(1.0 + cs), (1.0 + cs) / 2.0, 1.0 + alpha, -2.0 * cs, 1.0 - alpha),
            1 => ((1.0 - cs) / 2.0, 1.0 - cs, (1.0 - cs) / 2.0, 1.0 + alpha, -2.0 * cs, 1.0 - alpha),
            _ => (1.0 + alpha * a, -2.0 * cs, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * cs, 1.0 - alpha / a),
        };
        Self { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0, z1: 0.0, z2: 0.0 }
    }

    fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

struct Radio {
    voice: [Biquad; 5],
    hiss: [Biquad; 2],
    seed: u32,
    crackle: f32,
    fade: f32,
    lfo: f32,
    lfo_step: f32,
}

impl Radio {
    fn new(rate: f32) -> Self {
        Self {
            voice: [
                Biquad::new(0, 320.0, 0.707, 0.0, rate),
                Biquad::new(0, 320.0, 0.707, 0.0, rate),
                Biquad::new(1, 3400.0, 0.707, 0.0, rate),
                Biquad::new(1, 3400.0, 0.707, 0.0, rate),
                Biquad::new(2, 1600.0, 0.9, 5.0, rate),
            ],
            hiss: [Biquad::new(0, 900.0, 0.707, 0.0, rate), Biquad::new(1, 6000.0, 0.707, 0.0, rate)],
            seed: 0x1234_5678,
            crackle: 0.0,
            fade: 1.0,
            lfo: 0.0,
            lfo_step: 2.0 * PI * 0.23 / rate,
        }
    }

    fn rand(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    fn process(&mut self, l: f32, r: f32, effect: f32, noise: f32, active: bool) -> (f32, f32) {
        let mut m = (l + r) * 0.5;
        for f in self.voice.iter_mut() {
            m = f.run(m);
        }
        let drive = 1.0 + 5.0 * effect;
        m = (m * drive).tanh() / drive.tanh();

        self.lfo = (self.lfo + self.lfo_step) % (2.0 * PI);
        let target = 1.0 - 0.18 * noise * (0.5 + 0.5 * self.lfo.sin());
        self.fade += (target - self.fade) * 0.0005;
        m *= self.fade;

        if active && noise > 0.0 {
            let mut h = self.rand();
            for f in self.hiss.iter_mut() {
                h = f.run(h);
            }
            if self.rand() > 0.99985 {
                self.crackle = self.rand() * 0.6;
            }
            self.crackle *= 0.93;
            m += (h * 0.09 + self.crackle) * noise;
        }

        let wet = m * 1.4;
        (l * (1.0 - effect) + wet * effect, r * (1.0 - effect) + wet * effect)
    }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn name(d: &cpal::Device) -> String {
    d.description().map(|x| x.name().to_string()).unwrap_or_default()
}

fn find_input(host: &cpal::Host, wanted: &str) -> Option<cpal::Device> {
    let wanted = wanted.to_lowercase();
    host.input_devices().ok()?.find(|d| name(d).to_lowercase() == wanted)
}

fn find_output(host: &cpal::Host, wanted: &str) -> Option<cpal::Device> {
    let wanted = wanted.to_lowercase();
    host.output_devices().ok()?.find(|d| name(d).to_lowercase() == wanted)
}

struct Shared {
    buffer: Mutex<VecDeque<f32>>,
    source_rate: std::sync::atomic::AtomicU32,
    last_sound: AtomicU64,
}

fn build(from: &cpal::Device, to: &cpal::Device, settings: Arc<Mutex<Settings>>) -> Result<(cpal::Stream, cpal::Stream), String> {
    let shared = Arc::new(Shared {
        buffer: Mutex::new(VecDeque::with_capacity(48_000)),
        source_rate: std::sync::atomic::AtomicU32::new(48_000),
        last_sound: AtomicU64::new(0),
    });

    let in_cfg = from.default_input_config().map_err(|e| e.to_string())?;
    let in_channels = in_cfg.channels() as usize;
    let in_rate = in_cfg.sample_rate();
    shared.source_rate.store(in_rate, Ordering::Relaxed);
    let max_len = in_rate as usize * 2 * 150 / 1000;
    let in_format = in_cfg.sample_format();
    let push_shared = shared.clone();
    let push = move |data: &[f32]| {
        store_peak(&IN_PEAK, data);
        let mut loud = false;
        let mut buf = push_shared.buffer.lock().unwrap();
        for frame in data.chunks(in_channels) {
            let l = frame[0];
            let r = if in_channels > 1 { frame[1] } else { l };
            loud |= l.abs() > 0.0005 || r.abs() > 0.0005;
            buf.push_back(l);
            buf.push_back(r);
        }
        let len = buf.len();
        if len > max_len {
            buf.drain(..(len - max_len / 2) & !1);
        }
        drop(buf);
        if loud {
            push_shared.last_sound.store(now_ms(), Ordering::Relaxed);
        }
    };
    let err_in = |e| log::error!("capture stream: {e}");
    let input = match in_format {
        cpal::SampleFormat::F32 => from
            .build_input_stream(in_cfg.into(), move |d: &[f32], _| push(d), err_in, None)
            .map_err(|e| e.to_string())?,
        cpal::SampleFormat::I16 => {
            let mut tmp = Vec::new();
            from.build_input_stream(
                in_cfg.into(),
                move |d: &[i16], _| {
                    tmp.clear();
                    tmp.extend(d.iter().map(|s| *s as f32 / i16::MAX as f32));
                    push(&tmp);
                },
                err_in,
                None,
            )
            .map_err(|e| e.to_string())?
        }
        other => return Err(format!("unsupported capture format {other:?}")),
    };

    let out_cfg = to.default_output_config().map_err(|e| e.to_string())?;
    let out_channels = out_cfg.channels() as usize;
    let out_rate = out_cfg.sample_rate() as f32;
    let out_format = out_cfg.sample_format();
    let mut radio = Radio::new(out_rate);
    let mut pos = 0.0f32;
    let mut prev = (0.0f32, 0.0f32);
    let mut next = (0.0f32, 0.0f32);
    let mut cached = (true, 0.85f32, 0.35f32);
    let mut tick = 0u32;
    let render_shared = shared.clone();
    let mut render = move |out: &mut [f32]| {
        tick = tick.wrapping_add(1);
        if tick % 8 == 0 {
            if let Ok(s) = settings.try_lock() {
                cached = (s.fx, s.strength, s.noise);
            }
        }
        let (on, strength, noise) = cached;
        let effect = if on { strength } else { 0.0 };
        let noise = if on { noise } else { 0.0 };
        let active = now_ms().saturating_sub(render_shared.last_sound.load(Ordering::Relaxed)) < 1500;
        let step = render_shared.source_rate.load(Ordering::Relaxed) as f32 / out_rate;
        let mut buf = render_shared.buffer.lock().unwrap();
        for frame in out.chunks_mut(out_channels) {
            pos += step;
            while pos >= 1.0 {
                pos -= 1.0;
                prev = next;
                next = if buf.len() >= 2 { (buf.pop_front().unwrap(), buf.pop_front().unwrap()) } else { (0.0, 0.0) };
            }
            let l = prev.0 + (next.0 - prev.0) * pos;
            let r = prev.1 + (next.1 - prev.1) * pos;
            let (l, r) = radio.process(l, r, effect, noise, active);
            for (i, s) in frame.iter_mut().enumerate() {
                *s = match i {
                    0 => l,
                    1 => r,
                    _ => 0.0,
                };
            }
            if out_channels == 1 {
                frame[0] = (l + r) * 0.5;
            }
        }
    };
    let err_out = |e| log::error!("output stream: {e}");
    let output = match out_format {
        cpal::SampleFormat::F32 => to
            .build_output_stream(out_cfg.into(), move |d: &mut [f32], _| render(d), err_out, None)
            .map_err(|e| e.to_string())?,
        cpal::SampleFormat::I16 => {
            let mut tmp = Vec::new();
            to.build_output_stream(
                out_cfg.into(),
                move |d: &mut [i16], _| {
                    tmp.resize(d.len(), 0.0);
                    render(&mut tmp);
                    for (o, s) in d.iter_mut().zip(&tmp) {
                        *o = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                    }
                },
                err_out,
                None,
            )
            .map_err(|e| e.to_string())?
        }
        other => return Err(format!("unsupported output format {other:?}")),
    };
    input.play().map_err(|e| e.to_string())?;
    output.play().map_err(|e| e.to_string())?;
    Ok((input, output))
}

pub fn spawn(settings: Arc<Mutex<Settings>>, state: Arc<Mutex<AudioState>>, from_name: impl Fn() -> Option<String> + Send + 'static, to_name: impl Fn() -> Option<String> + Send + 'static, game_name: impl Fn() -> Option<String> + Send + 'static) {
    std::thread::spawn(move || {
        crate::devices::com_init();
        let host = cpal::default_host();
        let mut current: Option<(String, String)> = None;
        let mut streams: Option<(cpal::Stream, cpal::Stream)> = None;
        let mut watched: Option<(String, cpal::Stream)> = None;
        loop {
            let wanted = match (from_name(), to_name()) {
                (Some(f), Some(t)) if !f.is_empty() && !t.is_empty() => Some((f, t)),
                _ => None,
            };
            if wanted != current {
                streams = None;
                current = wanted.clone();
                let mut st = AudioState::default();
                if let Some((f, t)) = &wanted {
                    st.from = f.clone();
                    st.to = t.clone();
                    match (find_input(&host, f), find_output(&host, t)) {
                        (Some(i), Some(o)) => match build(&i, &o, settings.clone()) {
                            Ok(s) => {
                                log::info!("radio: {f} -> {t}");
                                streams = Some(s);
                                st.running = true;
                            }
                            Err(e) => st.error = e,
                        },
                        _ => st.error = "device not found".into(),
                    }
                }
                *state.lock().unwrap() = st;
            }
            let _ = &streams;
            let game = game_name();
            if game.as_deref() != watched.as_ref().map(|w| w.0.as_str()) {
                watched = None;
                GAME_PEAK.store(0, Ordering::Relaxed);
                if let Some(g) = game {
                    match find_input(&host, &g).map(|d| monitor(&d)) {
                        Some(Ok(s)) => watched = Some((g, s)),
                        Some(Err(e)) => log::warn!("monitor {g}: {e}"),
                        None => {}
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}
