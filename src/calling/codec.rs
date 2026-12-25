// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! H.264 encode/decode wrappers around the `openh264` crate (v0.9 API).
//!
//! Encoder: takes I420 YUV frames, produces H.264 NAL units.
//! Decoder: takes H.264 NAL units, produces I420 YUV frames.

use anyhow::{Context, Result};
use openh264::OpenH264API;
use openh264::decoder::{Decoder, DecoderConfig};
use openh264::encoder::{BitRate, Encoder, EncoderConfig, FrameRate, IntraFramePeriod, Profile};
use openh264::formats::YUVSource;

/// Wrapper to pass raw I420 data directly to openh264 encoder.
struct RawI420<'a> {
    data: &'a [u8],
    width: usize,
    height: usize,
}

impl<'a> YUVSource for RawI420<'a> {
    fn dimensions(&self) -> (usize, usize) {
        (self.width, self.height)
    }
    fn strides(&self) -> (usize, usize, usize) {
        (self.width, self.width / 2, self.width / 2)
    }
    fn y(&self) -> &[u8] {
        &self.data[..self.width * self.height]
    }
    fn u(&self) -> &[u8] {
        let y_size = self.width * self.height;
        let uv_size = (self.width / 2) * (self.height / 2);
        &self.data[y_size..y_size + uv_size]
    }
    fn v(&self) -> &[u8] {
        let y_size = self.width * self.height;
        let uv_size = (self.width / 2) * (self.height / 2);
        &self.data[y_size + uv_size..y_size + uv_size * 2]
    }
}

/// Decoded YUV frame ready for display.
pub struct DecodedFrame {
    pub width: u32,
    pub height: u32,
    /// I420 planar data: Y (w*h) + U (w*h/4) + V (w*h/4)
    pub data: Vec<u8>,
}

/// H.264 encoder: on the GPU (VA-API) when a realtime encoder can be made
/// there, OpenH264 otherwise.
pub struct H264Encoder {
    backend: Backend,
    width: u32,
    height: u32,
    /// What a realtime encoder was made for, to make OpenH264 the same
    /// when the GPU fails: (fps, kbps, keyframe_every).
    realtime: Option<(f32, u32, u32)>,
}

enum Backend {
    /// (Both boxed: OpenH264's encoder is some 7 KB, the GPU's 280 bytes.)
    Soft(Box<Encoder>),
    #[cfg(target_os = "linux")]
    Gpu(Box<super::vaapi_h264::Encoder>),
}

/// OpenH264 for live calls: constrained baseline (what WebRTC peers
/// decode everywhere), a keyframe every `keyframe_every` frames so a
/// receiver that lost packets recovers, frame skipping off.
fn soft_realtime(fps: f32, bitrate_kbps: u32, keyframe_every: u32) -> Result<Encoder> {
    let api = OpenH264API::from_source();
    let config = EncoderConfig::new()
        .max_frame_rate(FrameRate::from_hz(fps))
        .bitrate(BitRate::from_bps(bitrate_kbps * 1000))
        .profile(Profile::Baseline)
        .intra_frame_period(IntraFramePeriod::from_num_frames(keyframe_every))
        .skip_frames(false);
    Encoder::with_api_config(api, config).context("Failed to create openh264 encoder")
}

impl H264Encoder {
    /// Create a new (OpenH264) encoder for the given resolution.
    pub fn new(width: u32, height: u32, fps: f32, bitrate_kbps: u32) -> Result<Self> {
        let api = OpenH264API::from_source();
        let config = EncoderConfig::new()
            .max_frame_rate(FrameRate::from_hz(fps))
            .bitrate(BitRate::from_bps(bitrate_kbps * 1000));

        let encoder =
            Encoder::with_api_config(api, config).context("Failed to create openh264 encoder")?;

        Ok(Self {
            backend: Backend::Soft(Box::new(encoder)),
            width,
            height,
            realtime: None,
        })
    }

    /// An encoder for live calls: on the GPU where it has an H.264 encoder
    /// and `OST_VAAPI_ENCODE=1` asks for it (OpenH264 otherwise; see
    /// `vaapi_h264::enabled`), constrained baseline, a keyframe every
    /// `keyframe_every` frames, every frame sent. `max_kbps` is the most
    /// the peer takes (its level's bitrate; u32::MAX: no ceiling), which
    /// the GPU encoder's level stays within.
    pub fn new_realtime(
        width: u32,
        height: u32,
        fps: f32,
        bitrate_kbps: u32,
        keyframe_every: u32,
        max_kbps: u32,
    ) -> Result<Self> {
        #[cfg(target_os = "linux")]
        if super::vaapi_h264::enabled()
            && let Some(e) = super::vaapi_h264::Encoder::new(
                width,
                height,
                fps.round() as u32,
                bitrate_kbps,
                keyframe_every,
                max_kbps,
            )
        {
            return Ok(Self {
                backend: Backend::Gpu(Box::new(e)),
                width,
                height,
                realtime: Some((fps, bitrate_kbps, keyframe_every)),
            });
        }
        Ok(Self {
            backend: Backend::Soft(Box::new(soft_realtime(fps, bitrate_kbps, keyframe_every)?)),
            width,
            height,
            realtime: Some((fps, bitrate_kbps, keyframe_every)),
        })
    }

    /// Whether the GPU encodes.
    pub fn is_hardware(&self) -> bool {
        match self.backend {
            Backend::Soft(_) => false,
            #[cfg(target_os = "linux")]
            Backend::Gpu(_) => true,
        }
    }

    /// Change the target bitrate without a new encoder (and so without a
    /// keyframe), as a meeting's processor retunes it every second or so.
    pub fn set_bitrate(&mut self, kbps: u32) {
        if let Some(r) = self.realtime.as_mut() {
            r.1 = kbps;
        }
        let encoder = match &mut self.backend {
            Backend::Soft(e) => e,
            #[cfg(target_os = "linux")]
            Backend::Gpu(e) => {
                e.set_bitrate(kbps);
                return;
            }
        };
        let mut info = openh264_sys2::SBitrateInfo {
            iLayer: openh264_sys2::SPATIAL_LAYER_ALL,
            iBitrate: std::os::raw::c_int::try_from(u64::from(kbps) * 1000)
                .unwrap_or(std::os::raw::c_int::MAX),
        };
        // SAFETY: the encoder is initialised (it was made by `new` or
        // `new_realtime`), and SetOption(ENCODER_OPTION_BITRATE) takes a
        // pointer to an SBitrateInfo that lives across the call.
        let rc = unsafe {
            encoder.raw_api().set_option(
                openh264_sys2::ENCODER_OPTION_BITRATE,
                (&raw mut info).cast(),
            )
        };
        if rc != 0 {
            tracing::debug!(rc, kbps, "encoder bitrate change refused");
        }
    }

    /// Make the next frame a keyframe (a receiver asked: RTCP PLI/FIR).
    pub fn force_keyframe(&mut self) {
        match &mut self.backend {
            Backend::Soft(e) => e.force_intra_frame(),
            #[cfg(target_os = "linux")]
            Backend::Gpu(e) => e.force_keyframe(),
        }
    }

    /// Encode a raw I420 YUV frame into H.264 NAL units.
    ///
    /// Returns a Vec of NAL unit byte vectors (without start codes).
    pub fn encode(&mut self, yuv_data: &[u8]) -> Result<Vec<Vec<u8>>> {
        let expected_size =
            i420_len(self.width, self.height).context("The frame's size is too large to encode")?;
        if yuv_data.len() < expected_size {
            anyhow::bail!(
                "YUV frame too small: {} bytes, expected {}",
                yuv_data.len(),
                expected_size
            );
        }

        #[cfg(target_os = "linux")]
        if let Backend::Gpu(e) = &mut self.backend {
            if let Some(nals) = e.encode(yuv_data) {
                return Ok(nals);
            }
            // The GPU failed a frame: OpenH264 from here on (it starts
            // with a keyframe).
            let (fps, kbps, every) = self.realtime.unwrap_or((30.0, 1000, 60));
            tracing::warn!("video: the GPU couldn't encode H.264, encoding on the CPU");
            self.backend = Backend::Soft(Box::new(soft_realtime(fps, kbps, every)?));
        }
        let Backend::Soft(encoder) = &mut self.backend else {
            anyhow::bail!("no encoder");
        };

        let yuv = RawI420 {
            data: yuv_data,
            width: self.width as usize,
            height: self.height as usize,
        };

        let bitstream = encoder.encode(&yuv).context("openh264 encode failed")?;

        // Extract NAL units from the encoded bitstream
        let mut nals = Vec::new();
        for layer_idx in 0..bitstream.num_layers() {
            let layer = bitstream.layer(layer_idx);
            if let Some(layer) = layer {
                for nal_idx in 0..layer.nal_count() {
                    if let Some(nal_data) = layer.nal_unit(nal_idx) {
                        // openh264 returns NAL units with start codes -- strip them
                        let nal = strip_start_code(nal_data);
                        if !nal.is_empty() {
                            nals.push(nal.to_vec());
                        }
                    }
                }
            }
        }

        Ok(nals)
    }
}

/// H.264 decoder wrapper.
pub struct H264Decoder {
    decoder: Decoder,
}

impl H264Decoder {
    pub fn new() -> Result<Self> {
        let api = OpenH264API::from_source();
        let decoder = Decoder::with_api_config(api, DecoderConfig::new())
            .context("Failed to create openh264 decoder")?;
        Ok(Self { decoder })
    }

    /// Decode a single H.264 NAL unit.
    ///
    /// Returns a decoded YUV frame if the decoder produced output, None if
    /// it needs more data (e.g., SPS/PPS before IDR).
    pub fn decode(&mut self, nal: &[u8]) -> Result<Option<DecodedFrame>> {
        // openh264 expects NAL units with Annex B start codes
        let mut annexb = vec![0x00, 0x00, 0x00, 0x01];
        annexb.extend_from_slice(nal);

        match self.decoder.decode(&annexb) {
            Ok(Some(yuv)) => {
                let (w, h) = yuv.dimensions();
                let (y_stride, u_stride, v_stride) = yuv.strides();

                // Extract I420 planes
                let y_size = w * h;
                let uv_size = (w / 2) * (h / 2);
                let mut data = vec![0u8; y_size + uv_size * 2];

                // Copy Y plane (stride may be wider than width due to padding)
                for row in 0..h {
                    let src_start = row * y_stride;
                    let dst_start = row * w;
                    data[dst_start..dst_start + w]
                        .copy_from_slice(&yuv.y()[src_start..src_start + w]);
                }

                // Copy U plane
                let half_w = w / 2;
                let half_h = h / 2;
                for row in 0..half_h {
                    let src_start = row * u_stride;
                    let dst_start = y_size + row * half_w;
                    data[dst_start..dst_start + half_w]
                        .copy_from_slice(&yuv.u()[src_start..src_start + half_w]);
                }

                // Copy V plane
                for row in 0..half_h {
                    let src_start = row * v_stride;
                    let dst_start = y_size + uv_size + row * half_w;
                    data[dst_start..dst_start + half_w]
                        .copy_from_slice(&yuv.v()[src_start..src_start + half_w]);
                }

                Ok(Some(DecodedFrame {
                    width: w as u32,
                    height: h as u32,
                    data,
                }))
            }
            Ok(None) => Ok(None),
            Err(e) => {
                tracing::debug!("openh264 decode error: {:?}", e);
                Ok(None) // Don't bail -- decoder may recover on next NAL
            }
        }
    }
}

/// Strip Annex B start codes (0x00 0x00 0x01 or 0x00 0x00 0x00 0x01) from NAL data.
fn strip_start_code(data: &[u8]) -> &[u8] {
    if data.starts_with(&[0x00, 0x00, 0x00, 0x01]) {
        &data[4..]
    } else if data.starts_with(&[0x00, 0x00, 0x01]) {
        &data[3..]
    } else {
        data
    }
}

/// The bytes in a `width` x `height` I420 frame (Y, then U and V at a
/// quarter each), worked out in `usize` so a large size can't wrap.
fn i420_len(width: u32, height: u32) -> Option<usize> {
    (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(3)
        .map(|n| n / 2)
}

#[cfg(test)]
#[path = "codec_tests.rs"]
mod h264_tests;
