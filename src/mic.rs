//! Микрофон: список устройств и поток моно-отсчётов с исходной частотой.

use std::sync::mpsc::Sender;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, Stream, StreamConfig};

use crate::sys;

pub enum Sound {
    Part(Vec<f32>),
    /// Микрофон отключили посреди записи.
    Lost,
}

pub fn names() -> Vec<String> {
    let mut v: Vec<String> = cpal::default_host().input_devices().map(|d| d.filter_map(|d| d.name().ok()).collect()).unwrap_or_default();
    v.dedup();
    // ALSA показывает и служебные устройства: выводы, микшеры, преобразователи.
    #[cfg(target_os = "linux")]
    v.retain(|n| ["default", "pulse", "pipewire", "sysdefault:", "plughw:"].iter().any(|p| n.starts_with(p)));
    v
}

/// Начать запись. Пустое имя — микрофон, выбранный в системе; пропавший заменяется им же.
pub fn open(name: &str, tx: Sender<Sound>) -> Result<(Stream, u32), String> {
    #[cfg(target_os = "macos")]
    if sys::mic_denied() {
        return Err(sys::mic_access().into());
    }
    let host = cpal::default_host();
    let named = || host.input_devices().ok()?.find(|d| d.name().is_ok_and(|n| n == name));
    let dev = (!name.is_empty()).then(named).flatten().or_else(|| host.default_input_device()).ok_or(t!("Микрофон не найден", "No microphone found"))?;
    let conf = dev.default_input_config().map_err(|_| sys::mic_access())?;
    let c = conf.config();
    let stream = match conf.sample_format() {
        SampleFormat::F32 => build::<f32>(&dev, &c, tx),
        SampleFormat::I16 => build::<i16>(&dev, &c, tx),
        SampleFormat::I32 => build::<i32>(&dev, &c, tx),
        SampleFormat::U16 => build::<u16>(&dev, &c, tx),
        SampleFormat::U8 => build::<u8>(&dev, &c, tx),
        f => return Err(tf!("Формат микрофона не поддерживается: {f}", "Unsupported microphone format: {f}")),
    }
    .map_err(|e| tf!("Микрофон не включился: {e}", "The microphone did not start: {e}"))?;
    stream.play().map_err(|e| tf!("Микрофон не включился: {e}", "The microphone did not start: {e}"))?;
    Ok((stream, c.sample_rate.0))
}

fn build<T>(dev: &cpal::Device, conf: &StreamConfig, tx: Sender<Sound>) -> Result<Stream, cpal::BuildStreamError>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let ch = conf.channels as usize;
    let lost = tx.clone();
    dev.build_input_stream(
        conf,
        move |x: &[T], _: &_| {
            let mono = x.chunks(ch).map(|c| c.iter().map(|v| f32::from_sample_(*v)).sum::<f32>() / ch as f32);
            let _ = tx.send(Sound::Part(mono.collect()));
        },
        move |_| {
            let _ = lost.send(Sound::Lost);
        },
        None,
    )
}

/// Для проверок без микрофона (`DIKTOVKA_WAV`): отсчёты файла и его частота.
pub fn wav(path: &std::path::Path) -> Result<(Vec<f32>, u32), String> {
    let mut r = hound::WavReader::open(path).map_err(|e| e.to_string())?;
    let spec = r.spec();
    let k = 1.0 / (1i64 << (spec.bits_per_sample - 1)) as f32;
    let all: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => r.samples::<f32>().collect::<Result<_, _>>(),
        hound::SampleFormat::Int => r.samples::<i32>().map(|s| s.map(|v| v as f32 * k)).collect(),
    }
    .map_err(|e| e.to_string())?;
    let ch = spec.channels as usize;
    Ok((all.chunks(ch).map(|c| c.iter().sum::<f32>() / ch as f32).collect(), spec.sample_rate))
}
