//! # NeuroFlow - Production-Grade Multimedia Compression Framework
//! 
//! NeuroFlow unifies cutting-edge neural compression with FFmpeg-style versatility,
//! featuring three novel lossless codecs (NLV, POAL, MMLV) that guarantee bit-exact reconstruction.
//! 
//! ## Architecture
//! 
//! ```text
//! neuroflow/
//! ├── core/            # INT, entropy coder, quantisation
//! ├── codec/           # video & audio encoder/decoder (lossy + lossless)
//! ├── format/          # container mux/demux (mkv, mp4)
//! ├── filter/          # filter graph, built-in filters
//! ├── resample/        # scaler, audio resampler, pixel format conversion
//! ├── streaming/       # RTMP, SRT, HLS/DASH muxer
//! ├── cli/             # ffmpeg-like command line interface
//! └── common/          # SIMD helpers, error types, traits
//! ```
//! 
//! ## Features
//! 
//! - **NeuroFlow Base Codec**: Lossy compression with Invertible Neural Transform (INT)
//! - **NeuroLossless Video (NLV)**: Integer-only invertible transform with temporal prediction
//! - **Predicted Optimized Audio Lossless (POAL)**: Multi-channel adaptive prediction
//! - **Mixed Model Lossless Video (MMLV)**: Block-adaptive spatial/frequency prediction
//! 
//! ## Example Usage
//! 
//! ```rust,no_run
//! use neuroflow::codec::{VideoEncoder, AudioEncoder};
//! use neuroflow::common::{PixelFormat, SampleFormat};
//! 
//! // Encode video with NLV (lossless)
//! let mut encoder = VideoEncoder::new_neurolossless();
//! encoder.set_preset("fast");
//! 
//! // Encode audio with POAL (lossless)
//! let mut audio_enc = AudioEncoder::new_poal();
//! audio_enc.set_sample_rate(48000);
//! ```

pub mod common;
pub mod core;
pub mod codec;
pub mod format;
pub mod filter;
pub mod resample;
pub mod streaming;
pub mod metadata;
pub mod cli;

// Re-export commonly used types
pub use common::{Error, Result, PixelFormat, SampleFormat, Frame, AudioFrame};
pub use core::{EntropyCoder, Quantizer, NeuralTransform};
pub use codec::{VideoEncoder, VideoDecoder, AudioEncoder, AudioDecoder, VideoEncoderTrait, AudioEncoderTrait};
pub use filter::{FilterGraph, Filter};
pub use resample::{Scaler, AudioResampler};
pub use streaming::{HLSPackager, DASHPackager, ABRManager, ABRLadder};
pub use metadata::{StreamMetadata, HDRMetadata, SubtitleTrack, SubtitleFormat};
pub use cli::NeuroFlowCLI;

/// Library version
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Supported container formats
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerFormat {
    Matroska,
    MP4,
    WebM,
    RawVideo,
    RawAudio,
    /// Custom NeuroFlow container for lossless formats
    NeuroFlow,
}

/// Codec presets for speed/quality tradeoffs
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    UltraFast,
    Fast,
    Medium,
    Slow,
    VerySlow,
}

impl Default for Preset {
    fn default() -> Self {
        Preset::Medium
    }
}

/// Rate control modes
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateControlMode {
    /// Constant Quantizer Parameter
    CQP(f32),
    /// Constant Rate Factor (perceptual quality)
    CRF(f32),
    /// Average Bitrate
    ABR(u64),
    /// Variable Bitrate with 2-pass encoding
    VBR2Pass { target_bitrate: u64, max_bitrate: u64 },
}

impl Default for RateControlMode {
    fn default() -> Self {
        RateControlMode::CRF(23.0)
    }
}
