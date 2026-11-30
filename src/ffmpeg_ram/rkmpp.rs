use super::{
    decode::{DecodeContext, Decoder},
    encode::{EncodeContext, Encoder},
    CodecInfo, Priority,
};
use crate::{
    common::{DataFormat, DATA_H264_720P, DATA_H265_720P, TEST_TIMEOUT_MS},
    ffmpeg::{AVHWDeviceType::AV_HWDEVICE_TYPE_NONE, AVPixelFormat::AV_PIX_FMT_NV12},
};
use std::time::Instant;

const H264: &str = "h264_rkmpp";
const HEVC: &str = "hevc_rkmpp";

pub fn is_codec(name: &str) -> bool {
    matches!(name, H264 | HEVC)
}

fn candidates() -> [CodecInfo; 2] {
    [(H264, DataFormat::H264), (HEVC, DataFormat::H265)].map(|(name, format)| CodecInfo {
        name: name.to_owned(),
        format,
        priority: Priority::Best as i32,
        ..Default::default()
    })
}

pub(super) fn encoders(ctx: &EncodeContext, yuv: &[u8]) -> Vec<CodecInfo> {
    if ctx.pixfmt != AV_PIX_FMT_NV12 {
        return Vec::new();
    }
    candidates()
        .into_iter()
        .filter(|codec| {
            let config = EncodeContext {
                name: codec.name.clone(),
                ..ctx.clone()
            };
            let Ok(mut encoder) = Encoder::new(config) else {
                return false;
            };
            let start = Instant::now();
            for attempt in 0..3 {
                let Ok(packets) = encoder.encode(yuv, 33 * attempt) else {
                    break;
                };
                if start.elapsed().as_millis() >= TEST_TIMEOUT_MS as u128 {
                    break;
                }
                if packets
                    .iter()
                    .any(|packet| packet.key == 1 && !packet.data.is_empty())
                {
                    return true;
                }
            }
            false
        })
        .collect()
}

pub(super) fn decoders() -> Vec<CodecInfo> {
    candidates()
        .into_iter()
        .zip([DATA_H264_720P, DATA_H265_720P])
        .filter_map(|(codec, packet)| {
            let ctx = DecodeContext {
                name: codec.name.clone(),
                device_type: AV_HWDEVICE_TYPE_NONE,
                thread_count: 1,
            };
            let mut decoder = Decoder::new(ctx).ok()?;
            let start = Instant::now();
            let frames = decoder.decode(packet).ok()?;
            (start.elapsed().as_millis() < TEST_TIMEOUT_MS as u128
                && frames.iter().any(|frame| {
                    frame.pixfmt == AV_PIX_FMT_NV12
                        && frame.width == 1280
                        && frame.height == 720
                        && frame.data.len() == 2
                        && frame.data.iter().all(|plane| !plane.is_empty())
                }))
            .then_some(codec)
        })
        .collect()
}
