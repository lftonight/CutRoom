use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SfxInfo {
    pub id: String,
    pub name: String,
    pub category: String,
    pub duration: f64,
    pub description: String,
}

pub fn sfx_catalog() -> Vec<SfxInfo> {
    vec![
        // 转场与运镜
        SfxInfo { id: "whoosh_fast".into(), name: "快速嗖声".into(), category: "转场运镜".into(), duration: 0.45, description: "干脆利落的快速转场风声".into() },
        SfxInfo { id: "whoosh_soft".into(), name: "柔和风拂".into(), category: "转场运镜".into(), duration: 0.75, description: "丝滑轻柔的淡入/滑动转场".into() },
        SfxInfo { id: "whoosh_deep".into(), name: "电影巨风".into(), category: "转场运镜".into(), duration: 0.95, description: "低沉厚重的大场景切换风声".into() },
        SfxInfo { id: "swoosh_zoom".into(), name: "聚焦推进".into(), category: "转场运镜".into(), duration: 0.40, description: "专为镜头放大推近设计的聚焦音效".into() },
        SfxInfo { id: "riser_cinematic".into(), name: "高潮铺垫".into(), category: "转场运镜".into(), duration: 1.80, description: "电影感紧张上升音，用于切入重点前".into() },
        SfxInfo { id: "boom_impact".into(), name: "重低音冲击".into(), category: "转场运镜".into(), duration: 1.20, description: "震撼低音 Boom，适合大标题登场与重击运镜".into() },
        SfxInfo { id: "reverse_cymbal".into(), name: "反向镲片".into(), category: "转场运镜".into(), duration: 1.30, description: "经典反向吸入镲片，衔接高燃镜头".into() },
        // 弹窗与文字动效
        SfxInfo { id: "pop_bubble".into(), name: "清脆气泡 Pop".into(), category: "弹窗文字".into(), duration: 0.16, description: "经典清脆气泡弹出，配 Pop 文字或画中画".into() },
        SfxInfo { id: "pop_soft".into(), name: "柔和啵声".into(), category: "弹窗文字".into(), duration: 0.14, description: "轻柔标签与字幕弹出提示音".into() },
        SfxInfo { id: "click_mouse".into(), name: "鼠标点击".into(), category: "弹窗文字".into(), duration: 0.12, description: "逼真鼠标点击声，适合录屏操作演示".into() },
        SfxInfo { id: "keyboard_type".into(), name: "机械键盘打字".into(), category: "弹窗文字".into(), duration: 0.72, description: "清脆机械键盘连击，配打字机文字动效".into() },
        SfxInfo { id: "camera_shutter".into(), name: "相机快门".into(), category: "弹窗文字".into(), duration: 0.28, description: "经典单反双帘快门声，适合定格/截图强调".into() },
        SfxInfo { id: "glitch_zap".into(), name: "科技电流故障".into(), category: "弹窗文字".into(), duration: 0.30, description: "数字电流 Glitch，适合 AI/科技感切屏".into() },
        // 提示与情绪
        SfxInfo { id: "ding_bell".into(), name: "重点叮咚".into(), category: "提示情绪".into(), duration: 0.95, description: "清亮铃声，适合知识点划重点".into() },
        SfxInfo { id: "chime_success".into(), name: "成功和弦".into(), category: "提示情绪".into(), duration: 0.90, description: "愉悦上行大三和弦，适合揭晓结果/成功".into() },
        SfxInfo { id: "sparkle_magic".into(), name: "魔法星光".into(), category: "提示情绪".into(), duration: 1.10, description: "闪耀五声音阶星光，适合 AI 神奇效果".into() },
        SfxInfo { id: "error_buzz".into(), name: "避坑提示".into(), category: "提示情绪".into(), duration: 0.40, description: "温和双音下降提示，适合反面案例/避坑".into() },
        SfxInfo { id: "tick_countdown".into(), name: "倒计时滴答".into(), category: "提示情绪".into(), duration: 1.60, description: "三拍紧凑倒计时 + 终点叮声".into() },
        SfxInfo { id: "vinyl_scratch".into(), name: "黑胶急停".into(), category: "提示情绪".into(), duration: 0.44, description: "趣味黑胶刹车音效，适合神反转/吐槽".into() },
        SfxInfo { id: "applause_warm".into(), name: "温暖掌声".into(), category: "提示情绪".into(), duration: 1.80, description: "柔和演播室掌声氛围，适合片尾收尾".into() },
    ]
}

fn sfx_dir() -> PathBuf {
    let dir = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("CutRoom")
        .join("sfx");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }
    fn next_f64(&mut self) -> f64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        ((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0
    }
}

/// Simple 2-pole SVF (State Variable Filter) for clean sweeping lowpass/bandpass/highpass
struct Svf {
    ic1eq: f64,
    ic2eq: f64,
}
impl Svf {
    fn new() -> Self {
        Self { ic1eq: 0.0, ic2eq: 0.0 }
    }
    fn step(&mut self, v0: f64, cutoff: f64, q: f64, sr: f64) -> (f64, f64, f64) {
        let g = (PI * cutoff.clamp(30.0, sr * 0.44) / sr).tan();
        let k = 1.0 / q.max(0.5);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = v0 - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        self.ic1eq = 2.0 * v1 - self.ic1eq;
        self.ic2eq = 2.0 * v2 - self.ic2eq;
        let lp = v2;
        let bp = v1;
        let hp = v0 - k * v1 - v2;
        (lp, bp, hp)
    }
}

fn write_stereo_wav(path: &PathBuf, sr: u32, left: &[f64], right: &[f64]) -> Result<()> {
    let n = left.len().min(right.len());
    let data_bytes = (n * 4) as u32;
    let mut buf = Vec::with_capacity(44 + data_bytes as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    buf.extend_from_slice(b"WAVEfmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&2u16.to_le_bytes()); // Stereo
    buf.extend_from_slice(&sr.to_le_bytes());
    buf.extend_from_slice(&(sr * 4).to_le_bytes());
    buf.extend_from_slice(&4u16.to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());

    // Normalize safely with soft tanh ceiling so every SFX is punchy & click-free
    let peak = left
        .iter()
        .chain(right.iter())
        .map(|v| v.abs())
        .fold(0.001_f64, f64::max);
    let gain = (0.88 / peak).min(1.8);
    let fade_n = (sr as usize / 200).min(n / 6).max(1);

    for i in 0..n {
        let mut env = 1.0;
        if i < fade_n {
            env = i as f64 / fade_n as f64;
        } else if i > n - fade_n {
            env = (n - i) as f64 / fade_n as f64;
        }
        let l = (left[i] * gain * env).tanh().clamp(-0.99, 0.99);
        let r = (right[i] * gain * env).tanh().clamp(-0.99, 0.99);
        buf.extend_from_slice(&((l * 32767.0) as i16).to_le_bytes());
        buf.extend_from_slice(&((r * 32767.0) as i16).to_le_bytes());
    }
    std::fs::write(path, buf)?;
    Ok(())
}

/// Ensures the requested SFX WAV exists in local cache (synthesizes once in <5ms, CC0/MIT).
pub fn ensure_sfx_wav(id: &str) -> Result<PathBuf> {
    let info = sfx_catalog()
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| anyhow::anyhow!("Unknown SFX id: {id}"))?;

    let path = sfx_dir().join(format!("sfx_{}_v1.wav", info.id));
    if path.exists() && std::fs::metadata(&path).map(|m| m.len() > 256).unwrap_or(false) {
        return Ok(path);
    }

    let sr = 48_000u32;
    let srf = sr as f64;
    let total = (info.duration * srf).round() as usize;
    let mut left = vec![0.0_f64; total];
    let mut right = vec![0.0_f64; total];
    let mut rng = Rng::new(0xC0FFEE_12345678 ^ total as u64);
    let mut svf_l = Svf::new();
    let mut svf_r = Svf::new();

    match id {
        "whoosh_fast" | "whoosh_soft" | "whoosh_deep" => {
            let (f_lo, f_hi, q, sub_amt) = match id {
                "whoosh_fast" => (240.0, 2600.0, 2.2, 0.25),
                "whoosh_soft" => (320.0, 1500.0, 1.4, 0.08),
                _ => (95.0, 950.0, 1.8, 0.55),
            };
            let mut phase = 0.0;
            for i in 0..total {
                let u = i as f64 / total as f64;
                let bell = (u * PI).sin().powf(1.4);
                let fc = f_lo + (f_hi - f_lo) * bell.powf(1.6);
                let nl = rng.next_f64();
                let nr = rng.next_f64();
                let (_, bpl, _) = svf_l.step(nl, fc, q, srf);
                let (_, bpr, _) = svf_r.step(nr, fc * 1.04, q, srf);
                phase += 2.0 * PI * (55.0 + 70.0 * bell) / srf;
                let sub = phase.sin() * sub_amt * bell;
                let pan = 0.5 + 0.35 * (u * 2.0 - 1.0);
                left[i] = (bpl * 0.9 + sub) * bell * (1.0 - pan * 0.3);
                right[i] = (bpr * 0.9 + sub) * bell * (0.7 + pan * 0.3);
            }
        }
        "swoosh_zoom" => {
            let mut phase = 0.0;
            for i in 0..total {
                let u = i as f64 / total as f64;
                let env = (u * PI).sin().powf(0.9);
                let fc = 300.0 * (8.0_f64).powf(u);
                let (_, bpl, _) = svf_l.step(rng.next_f64(), fc, 3.0, srf);
                let (_, bpr, _) = svf_r.step(rng.next_f64(), fc * 1.03, 3.0, srf);
                phase += 2.0 * PI * (180.0 + 520.0 * u * u) / srf;
                let tone = phase.sin() * 0.35 * env;
                left[i] = bpl * env * 0.8 + tone;
                right[i] = bpr * env * 0.8 + tone;
            }
        }
        "riser_cinematic" => {
            let mut p1 = 0.0;
            let mut p2 = 0.0;
            for i in 0..total {
                let u = i as f64 / total as f64;
                let env = u.powf(1.8) * if u > 0.96 { (1.0 - u) / 0.04 } else { 1.0 };
                let freq = 65.0 * (12.0_f64).powf(u * u);
                p1 += 2.0 * PI * freq / srf;
                p2 += 2.0 * PI * (freq * 1.503) / srf;
                let (_, bpl, _) = svf_l.step(rng.next_f64(), 300.0 + 3800.0 * u * u, 2.5, srf);
                let (_, bpr, _) = svf_r.step(rng.next_f64(), 320.0 + 3900.0 * u * u, 2.5, srf);
                let synth = (p1.sin() * 0.45 + p2.sin() * 0.25) * env;
                left[i] = synth + bpl * env * 0.7;
                right[i] = synth + bpr * env * 0.7;
            }
        }
        "boom_impact" => {
            let mut phase = 0.0;
            for i in 0..total {
                let t = i as f64 / srf;
                let env = (-t * 3.1).exp();
                let freq = 36.0 + 95.0 * (-t * 14.0).exp();
                phase += 2.0 * PI * freq / srf;
                let sub = phase.sin() * env;
                let hit = if t < 0.04 {
                    let (lp, _, _) = svf_l.step(rng.next_f64(), 1800.0, 1.0, srf);
                    lp * (-t * 60.0).exp() * 1.1
                } else {
                    0.0
                };
                let (lp_tail, _, _) = svf_r.step(rng.next_f64(), 240.0, 1.2, srf);
                let val = sub + hit + lp_tail * (-t * 4.5).exp() * 0.35;
                left[i] = val;
                right[i] = val;
            }
        }
        "reverse_cymbal" => {
            for i in 0..total {
                let u = i as f64 / total as f64;
                let env = u.powf(3.0) * if u > 0.97 { (1.0 - u) / 0.03 } else { 1.0 };
                let (_, _, hpl) = svf_l.step(rng.next_f64(), 2200.0 + 3200.0 * u, 1.4, srf);
                let (_, _, hpr) = svf_r.step(rng.next_f64(), 2400.0 + 3100.0 * u, 1.4, srf);
                let t = i as f64 / srf;
                let metal = (2.0 * PI * 3110.0 * t).sin() * (2.0 * PI * 4720.0 * t).sin() * 0.2;
                left[i] = (hpl + metal) * env;
                right[i] = (hpr - metal) * env;
            }
        }
        "pop_bubble" | "pop_soft" => {
            let (f0, f1, decay) = if id == "pop_bubble" {
                (260.0, 1080.0, 26.0)
            } else {
                (380.0, 720.0, 32.0)
            };
            let mut phase = 0.0;
            for i in 0..total {
                let t = i as f64 / srf;
                let env = (1.0 - (-t * 280.0).exp()) * (-t * decay).exp();
                let freq = f0 + (f1 - f0) * (1.0 - (-t * 45.0).exp());
                phase += 2.0 * PI * freq / srf;
                let v = (phase.sin() + 0.18 * (2.0 * phase).sin()) * env;
                left[i] = v;
                right[i] = v;
            }
        }
        "click_mouse" => {
            for i in 0..total {
                let t = i as f64 / srf;
                let (_, bp1, _) = svf_l.step(rng.next_f64(), 3400.0, 2.8, srf);
                let (_, bp2, _) = svf_r.step(rng.next_f64(), 2500.0, 2.4, srf);
                let down = (-t * 240.0).exp();
                let up = if t > 0.042 { (-(t - 0.042) * 260.0).exp() * 0.65 } else { 0.0 };
                let v = bp1 * down + bp2 * up;
                left[i] = v;
                right[i] = v;
            }
        }
        "keyboard_type" => {
            let hits = [0.01, 0.11, 0.20, 0.33, 0.44, 0.56];
            for i in 0..total {
                let t = i as f64 / srf;
                let mut sum_l = 0.0;
                let mut sum_r = 0.0;
                for (k, &h) in hits.iter().enumerate() {
                    if t >= h && t < h + 0.045 {
                        let dt = t - h;
                        let e = (-dt * 140.0).exp();
                        let f = 2200.0 + (k as f64 * 310.0) % 1400.0;
                        let (_, b, _) = svf_l.step(rng.next_f64(), f, 3.0, srf);
                        let thock = (2.0 * PI * (240.0 + k as f64 * 18.0) * dt).sin() * (-dt * 95.0).exp() * 0.45;
                        let s = (b * 0.8 + thock) * e;
                        if k % 2 == 0 { sum_l += s; sum_r += s * 0.82; } else { sum_l += s * 0.82; sum_r += s; }
                    }
                }
                left[i] = sum_l;
                right[i] = sum_r;
            }
        }
        "camera_shutter" => {
            for i in 0..total {
                let t = i as f64 / srf;
                let (_, b1, _) = svf_l.step(rng.next_f64(), 4200.0, 1.8, srf);
                let (_, b2, _) = svf_r.step(rng.next_f64(), 1900.0, 2.2, srf);
                let c1 = (-t * 110.0).exp();
                let c2 = if t > 0.075 { (-(t - 0.075) * 95.0).exp() * 0.85 } else { 0.0 };
                let body = (2.0 * PI * 680.0 * t).sin() * c1 * 0.25;
                let v = b1 * c1 * 0.9 + b2 * c2 + body;
                left[i] = v;
                right[i] = v;
            }
        }
        "glitch_zap" => {
            for i in 0..total {
                let t = i as f64 / srf;
                let env = (1.0 - t / info.duration).powf(0.7);
                let step_f = 180.0 + (((t * 55.0).floor() as i32 * 397) % 1400) as f64;
                let raw = (2.0 * PI * step_f * t).sin() * (2.0 * PI * 93.0 * t).sin();
                let crushed = (raw * 5.0).round() / 5.0;
                let (_, _, hp) = svf_l.step(rng.next_f64(), 2600.0, 1.6, srf);
                let gate = if ((t * 42.0) as i32) % 3 == 0 { 0.2 } else { 1.0 };
                left[i] = (crushed * 0.7 + hp * 0.35) * env * gate;
                right[i] = (crushed * 0.7 - hp * 0.35) * env * gate;
            }
        }
        "ding_bell" => {
            let freqs = [(1046.5, 1.0, 3.2), (2093.0, 0.45, 5.2), (3136.0, 0.22, 8.0), (4186.0, 0.1, 11.0)];
            for i in 0..total {
                let t = i as f64 / srf;
                let atk = 1.0 - (-t * 320.0).exp();
                let mut v = 0.0;
                for &(f, amp, dec) in &freqs {
                    v += (2.0 * PI * f * t).sin() * amp * (-t * dec).exp();
                }
                left[i] = v * atk;
                right[i] = v * atk;
            }
        }
        "chime_success" => {
            let notes = [(0.0, 523.25), (0.09, 659.25), (0.18, 783.99), (0.28, 1046.5)];
            for i in 0..total {
                let t = i as f64 / srf;
                let mut l = 0.0;
                let mut r = 0.0;
                for (idx, &(st, f)) in notes.iter().enumerate() {
                    if t >= st {
                        let dt = t - st;
                        let env = (1.0 - (-dt * 240.0).exp()) * (-dt * 4.5).exp();
                        let s = ((2.0 * PI * f * dt).sin() + 0.3 * (2.0 * PI * f * 2.0 * dt).sin()) * env;
                        let pan = idx as f64 / 3.0;
                        l += s * (1.0 - pan * 0.35);
                        r += s * (0.65 + pan * 0.35);
                    }
                }
                left[i] = l;
                right[i] = r;
            }
        }
        "sparkle_magic" => {
            let notes = [1046.5, 1174.7, 1318.5, 1568.0, 1760.0, 2093.0, 2349.3, 2637.0];
            for i in 0..total {
                let t = i as f64 / srf;
                let mut l = 0.0;
                let mut r = 0.0;
                for (idx, &f) in notes.iter().enumerate() {
                    let st = idx as f64 * 0.075;
                    if t >= st {
                        let dt = t - st;
                        let env = (1.0 - (-dt * 250.0).exp()) * (-dt * 6.5).exp();
                        let s = (2.0 * PI * f * dt).sin() * env * 0.45;
                        let p = if idx % 2 == 0 { 0.25 } else { 0.75 };
                        l += s * (1.0 - p * 0.5);
                        r += s * (0.5 + p * 0.5);
                    }
                }
                left[i] = l;
                right[i] = r;
            }
        }
        "error_buzz" => {
            for i in 0..total {
                let t = i as f64 / srf;
                let v1 = if t < 0.16 {
                    let e = (-t * 14.0).exp();
                    ((2.0 * PI * 270.0 * t).sin() + 0.4 * (2.0 * PI * 540.0 * t).sin()) * e
                } else {
                    0.0
                };
                let v2 = if t >= 0.17 {
                    let dt = t - 0.17;
                    let e = (-dt * 12.0).exp();
                    ((2.0 * PI * 195.0 * dt).sin() + 0.4 * (2.0 * PI * 390.0 * dt).sin()) * e
                } else {
                    0.0
                };
                left[i] = v1 + v2;
                right[i] = v1 + v2;
            }
        }
        "tick_countdown" => {
            for i in 0..total {
                let t = i as f64 / srf;
                let mut v = 0.0;
                for &st in &[0.0, 0.45, 0.90] {
                    if t >= st && t < st + 0.08 {
                        let dt = t - st;
                        v += (2.0 * PI * 920.0 * dt).sin() * (-dt * 65.0).exp() * 0.85;
                    }
                }
                if t >= 1.32 {
                    let dt = t - 1.32;
                    v += (2.0 * PI * 1318.5 * dt).sin() * (-dt * 9.0).exp();
                }
                left[i] = v;
                right[i] = v;
            }
        }
        "vinyl_scratch" => {
            let mut phase = 0.0;
            for i in 0..total {
                let u = i as f64 / total as f64;
                let env = (1.0 - u).powf(0.6);
                let freq = 620.0 * (1.0 - 0.82 * u) + 180.0 * (u * 5.0 * PI).sin();
                phase += 2.0 * PI * freq.max(40.0) / srf;
                let (_, bp, _) = svf_l.step(rng.next_f64(), 1600.0 * (1.0 - 0.6 * u), 2.2, srf);
                let v = (phase.sin() * 0.65 + (phase * 2.0).sin() * 0.25 + bp * 0.4) * env;
                left[i] = v;
                right[i] = v;
            }
        }
        "applause_warm" => {
            for i in 0..total {
                let u = i as f64 / total as f64;
                let env = (u * 4.5).min(1.0) * (1.0 - u).powf(0.9);
                let t = i as f64 / srf;
                let mod_l = 0.55 + 0.45 * ((2.0 * PI * 11.3 * t).sin() * (2.0 * PI * 7.1 * t).cos()).abs();
                let mod_r = 0.55 + 0.45 * ((2.0 * PI * 12.7 * t).sin() * (2.0 * PI * 6.4 * t).cos()).abs();
                let (_, bpl, _) = svf_l.step(rng.next_f64(), 1450.0, 1.1, srf);
                let (_, bpr, _) = svf_r.step(rng.next_f64(), 1550.0, 1.1, srf);
                left[i] = bpl * env * mod_l;
                right[i] = bpr * env * mod_r;
            }
        }
        _ => {}
    }

    write_stereo_wav(&path, sr, &left, &right)?;
    Ok(path)
}
