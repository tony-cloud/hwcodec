#![allow(non_upper_case_globals)]
#![allow(non_camel_case_types)]
#![allow(non_snake_case)]

use crate::common::DataFormat::{self, *};
use crate::ffmpeg::{
    AVHWDeviceType::{self, *},
    AVPixelFormat,
};
use serde_derive::{Deserialize, Serialize};
use std::ffi::c_int;

include!(concat!(env!("OUT_DIR"), "/ffmpeg_ram_ffi.rs"));

pub mod decode;
pub mod encode;
#[cfg(all(feature = "rkmpp", target_os = "linux", target_arch = "aarch64"))]
pub mod rkmpp;

pub enum Priority {
    Best = 0,
    Good = 1,
    Normal = 2,
    Soft = 3,
    Bad = 4,
}

#[derive(Debug, Eq, PartialEq, Clone, Serialize, Deserialize)]
pub struct CodecInfo {
    pub name: String,
    #[serde(skip)]
    pub mc_name: Option<String>,
    pub format: DataFormat,
    pub priority: i32,
    pub hwdevice: AVHWDeviceType,
}

impl Default for CodecInfo {
    fn default() -> Self {
        Self {
            name: Default::default(),
            mc_name: Default::default(),
            format: DataFormat::H264,
            priority: Default::default(),
            hwdevice: AVHWDeviceType::AV_HWDEVICE_TYPE_NONE,
        }
    }
}

impl CodecInfo {
    pub fn prioritized(coders: Vec<CodecInfo>) -> CodecInfos {
        let mut h264: Option<CodecInfo> = None;
        let mut h265: Option<CodecInfo> = None;
        let mut vp8: Option<CodecInfo> = None;
        let mut vp9: Option<CodecInfo> = None;
        let mut av1: Option<CodecInfo> = None;

        for coder in coders {
            match coder.format {
                DataFormat::H264 => match &h264 {
                    Some(old) => {
                        if old.priority > coder.priority {
                            h264 = Some(coder)
                        }
                    }
                    None => h264 = Some(coder),
                },
                DataFormat::H265 => match &h265 {
                    Some(old) => {
                        if old.priority > coder.priority {
                            h265 = Some(coder)
                        }
                    }
                    None => h265 = Some(coder),
                },
                DataFormat::VP8 => match &vp8 {
                    Some(old) => {
                        if old.priority > coder.priority {
                            vp8 = Some(coder)
                        }
                    }
                    None => vp8 = Some(coder),
                },
                DataFormat::VP9 => match &vp9 {
                    Some(old) => {
                        if old.priority > coder.priority {
                            vp9 = Some(coder)
                        }
                    }
                    None => vp9 = Some(coder),
                },
                DataFormat::AV1 => match &av1 {
                    Some(old) => {
                        if old.priority > coder.priority {
                            av1 = Some(coder)
                        }
                    }
                    None => av1 = Some(coder),
                },
            }
        }
        CodecInfos {
            h264,
            h265,
            vp8,
            vp9,
            av1,
        }
    }

    pub fn is_hardware(&self) -> bool {
        self.hwdevice != AV_HWDEVICE_TYPE_NONE
            || self.name.ends_with("_rkmpp")
            || self.name.ends_with("_qsv")
            || self.name.ends_with("_cuvid")
            || self.name.ends_with("_mediacodec")
    }

    pub fn soft() -> CodecInfos {
        CodecInfos {
            h264: Some(CodecInfo {
                name: "h264".to_owned(),
                mc_name: Default::default(),
                format: H264,
                hwdevice: AV_HWDEVICE_TYPE_NONE,
                priority: Priority::Soft as _,
            }),
            h265: Some(CodecInfo {
                name: "hevc".to_owned(),
                mc_name: Default::default(),
                format: H265,
                hwdevice: AV_HWDEVICE_TYPE_NONE,
                priority: Priority::Soft as _,
            }),
            vp8: None,
            vp9: None,
            av1: None,
        }
    }
}

#[derive(Debug, Eq, PartialEq, Clone, Serialize, Deserialize)]
pub struct CodecInfos {
    pub h264: Option<CodecInfo>,
    pub h265: Option<CodecInfo>,
    pub vp8: Option<CodecInfo>,
    pub vp9: Option<CodecInfo>,
    pub av1: Option<CodecInfo>,
}

impl CodecInfos {
    pub fn serialize(&self) -> Result<String, ()> {
        match serde_json::to_string_pretty(self) {
            Ok(s) => Ok(s),
            Err(_) => Err(()),
        }
    }

    pub fn deserialize(s: &str) -> Result<Self, ()> {
        match serde_json::from_str(s) {
            Ok(c) => Ok(c),
            Err(_) => Err(()),
        }
    }
}

pub fn ffmpeg_linesize_offset_length(
    pixfmt: AVPixelFormat,
    width: usize,
    height: usize,
    align: usize,
) -> Result<(Vec<i32>, Vec<i32>, i32), ()> {
    let mut linesize = Vec::<c_int>::new();
    linesize.resize(AV_NUM_DATA_POINTERS as _, 0);
    let mut offset = Vec::<c_int>::new();
    offset.resize(AV_NUM_DATA_POINTERS as _, 0);
    let mut length = Vec::<c_int>::new();
    length.resize(1, 0);
    unsafe {
        if ffmpeg_ram_get_linesize_offset_length(
            pixfmt as _,
            width as _,
            height as _,
            align as _,
            linesize.as_mut_ptr(),
            offset.as_mut_ptr(),
            length.as_mut_ptr(),
        ) == 0
        {
            return Ok((linesize, offset, length[0]));
        }
    }

    Err(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codec_info_is_hardware_distinguishes_soft_and_hw_decoders() {
        let soft = CodecInfo::soft();
        assert!(!soft.h264.as_ref().unwrap().is_hardware());
        assert!(!soft.h265.as_ref().unwrap().is_hardware());

        for (name, hwdevice, format) in [
            ("av1", AV_HWDEVICE_TYPE_VAAPI, AV1),
            ("vp9", AV_HWDEVICE_TYPE_D3D11VA, VP9),
            ("vp8", AV_HWDEVICE_TYPE_CUDA, VP8),
            ("vp9", AV_HWDEVICE_TYPE_VIDEOTOOLBOX, VP9),
            ("vp8_qsv", AV_HWDEVICE_TYPE_NONE, VP8),
            ("vp8_rkmpp", AV_HWDEVICE_TYPE_NONE, VP8),
            ("vp9_rkmpp", AV_HWDEVICE_TYPE_NONE, VP9),
            ("av1_rkmpp", AV_HWDEVICE_TYPE_NONE, AV1),
        ] {
            let info = CodecInfo {
                name: name.to_owned(),
                format,
                hwdevice,
                priority: Priority::Best as i32,
                ..Default::default()
            };
            assert!(info.is_hardware(), "{name} should be reported as hardware");
        }
    }

    #[test]
    fn prioritized_picks_best_entry_per_codec_including_vp8_vp9_av1() {
        let best = CodecInfo::prioritized(vec![
            CodecInfo {
                name: "av1_vaapi".into(),
                format: AV1,
                priority: Priority::Good as i32,
                ..Default::default()
            },
            CodecInfo {
                name: "av1_amf".into(),
                format: AV1,
                priority: Priority::Best as i32,
                ..Default::default()
            },
            CodecInfo {
                name: "vp9_vaapi".into(),
                format: VP9,
                priority: Priority::Good as i32,
                ..Default::default()
            },
            CodecInfo {
                name: "vp8_vaapi".into(),
                format: VP8,
                priority: Priority::Good as i32,
                ..Default::default()
            },
        ]);
        assert_eq!(best.av1.unwrap().name, "av1_amf");
        assert_eq!(best.vp9.unwrap().name, "vp9_vaapi");
        assert_eq!(best.vp8.unwrap().name, "vp8_vaapi");
    }
}
