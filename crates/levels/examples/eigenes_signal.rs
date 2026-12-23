//! Selbsttest: spielt 2 Sekunden lang einen sehr leisen Ton und schneidet ihn über die eigene PID mit.
//! `cargo run -p saite-levels --example eigenes_signal`

use std::error::Error;
use std::f32::consts::{SQRT_2, TAU};
use std::thread;
use std::time::{Duration, Instant};

use saite_levels::Meter;
use wasapi::{DeviceEnumerator, Direction, SampleType, StreamMode, WaveFormat};

const RATE: usize = 48_000;
const HZ: f32 = 440.0;
/// −40 dBFS Spitze
const AMPLITUDE: f32 = 0.01;
const LENGTH: usize = 2 * RATE;
/// Weicher Anfang und Schluss gegen Knacken
const RAMP: usize = RATE / 50;

fn main() -> Result<(), Box<dyn Error>> {
    wasapi::initialize_mta().ok()?;
    let device = DeviceEnumerator::new()?.get_default_device(Direction::Render)?;
    let mut client = device.get_iaudioclient()?;
    let format = WaveFormat::new(32, 32, SampleType::Float, RATE, 2, None);
    let mode = StreamMode::PollingShared { autoconvert: true, buffer_duration_hns: 1_000_000 };
    client.initialize_client(&format, Direction::Render, mode, None)?;
    let render = client.get_audiorenderclient()?;

    let meter = Meter::start(std::process::id());
    meter.set_active(true);
    thread::sleep(Duration::from_millis(300));

    let mut frame = 0;
    let mut bytes = Vec::new();
    let mut levels = Vec::new();
    let mut first_sound = None;
    let mut loudness: f32 = 0.0;
    let mut travel: f32 = 0.0;
    let start = Instant::now();
    client.start_stream()?;
    while start.elapsed() < Duration::from_millis(2_200) {
        let free = client.get_available_space_in_frames()? as usize;
        bytes.clear();
        for _ in 0..free {
            let ramp = (frame.min(LENGTH.saturating_sub(frame)) as f32 / RAMP as f32).min(1.0);
            let sample = (TAU * (HZ * frame as f32 / RATE as f32).fract()).sin() * AMPLITUDE * ramp;
            (0..2).for_each(|_| bytes.extend_from_slice(&sample.to_le_bytes()));
            frame += 1;
        }
        if free > 0 {
            render.write_to_device(&bytes, None)?;
        }
        thread::sleep(Duration::from_millis(10));

        let db = meter.level_db();
        if db > -60.0 {
            first_sound.get_or_insert_with(|| start.elapsed());
        }
        // Mitte des Tons, ohne Rampen und Laufzeit
        if (500..1_800).contains(&start.elapsed().as_millis()) {
            levels.push(db);
        }
        let shot = meter.snapshot();
        loudness = loudness.max(shot.loudness);
        travel = travel.max(shot.hist[0] * 11.0);
    }
    client.stop_stream()?;

    let expected = 20.0 * (AMPLITUDE / SQRT_2).log10();
    let mean = levels.iter().sum::<f32>() / levels.len().max(1) as f32;
    let low = levels.iter().copied().fold(f32::INFINITY, f32::min);
    let high = levels.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    println!("erwartet  {expected:.2} dBFS (RMS)");
    println!("gemessen  {mean:.2} dBFS, von {low:.2} bis {high:.2}, {} Werte", levels.len());
    println!("erster Ton nach {first_sound:?}, laut höchstens {loudness:.2}, Ausschlag höchstens {travel:.2} Punkte");
    if (mean - expected).abs() > 1.0 {
        return Err("Der Mitschnitt weicht mehr als 1 dB ab.".into());
    }
    println!("Mitschnitt funktioniert.");
    Ok(())
}
