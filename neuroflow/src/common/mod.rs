//! Common types, traits, and utilities for NeuroFlow

use std::sync::Arc;
use thiserror::Error;

/// Result type alias for NeuroFlow operations
pub type Result<T> = std::result::Result<T, Error>;

/// NeuroFlow error types
#[derive(Error, Debug)]
pub enum Error {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    
    #[error("Encoding error: {0}")]
    Encoding(String),
    
    #[error("Decoding error: {0}")]
    Decoding(String),
    
    #[error("Invalid format: {0}")]
    InvalidFormat(String),
    
    #[error("Configuration error: {0}")]
    Config(String),
    
    #[error("Resource exhausted: {0}")]
    ResourceExhausted(String),
    
    #[error("Not implemented: {0}")]
    NotImplemented(String),
    
    #[error("Frame buffer error: {0}")]
    FrameBuffer(String),
    
    #[error("Motion estimation error: {0}")]
    MotionEstimation(String),
    
    #[error("Neural network error: {0}")]
    NeuralNetwork(String),
    
    #[error("Container error: {0}")]
    Container(String),
    
    #[error("Filter graph error: {0}")]
    FilterGraph(String),
    
    #[error("Rate control error: {0}")]
    RateControl(String),
}

/// Video pixel formats supported by NeuroFlow
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    YUV420P,
    YUV422P,
    YUV444P,
    YUV420P10,
    YUV422P10,
    YUV444P10,
    RGB24,
    RGB48,
    GRAY8,
    GRAY16,
}

impl PixelFormat {
    /// Returns the number of bytes per pixel
    pub fn bytes_per_pixel(&self) -> usize {
        match self {
            PixelFormat::YUV420P => 1, // Average (considering subsampling)
            PixelFormat::YUV422P => 2,
            PixelFormat::YUV444P => 3,
            PixelFormat::YUV420P10 => 2,
            PixelFormat::YUV422P10 => 3,
            PixelFormat::YUV444P10 => 5,
            PixelFormat::RGB24 => 3,
            PixelFormat::RGB48 => 6,
            PixelFormat::GRAY8 => 1,
            PixelFormat::GRAY16 => 2,
        }
    }
    
    /// Returns whether this is a planar format
    pub fn is_planar(&self) -> bool {
        matches!(self, 
            PixelFormat::YUV420P | PixelFormat::YUV422P | PixelFormat::YUV444P |
            PixelFormat::YUV420P10 | PixelFormat::YUV422P10 | PixelFormat::YUV444P10
        )
    }
    
    /// Returns the bit depth
    pub fn bit_depth(&self) -> u8 {
        match self {
            PixelFormat::YUV420P | PixelFormat::YUV422P | PixelFormat::YUV444P |
            PixelFormat::RGB24 | PixelFormat::GRAY8 => 8,
            PixelFormat::YUV420P10 | PixelFormat::YUV422P10 | PixelFormat::YUV444P10 |
            PixelFormat::RGB48 | PixelFormat::GRAY16 => 10,
        }
    }
}

/// Audio sample formats
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleFormat {
    U8,
    I16,
    I32,
    F32,
    F64,
}

impl SampleFormat {
    pub fn bytes_per_sample(&self) -> usize {
        match self {
            SampleFormat::U8 => 1,
            SampleFormat::I16 => 2,
            SampleFormat::I32 | SampleFormat::F32 => 4,
            SampleFormat::F64 => 8,
        }
    }
    
    pub fn is_float(&self) -> bool {
        matches!(self, SampleFormat::F32 | SampleFormat::F64)
    }
}

/// Zero-copy frame buffer using Arc for reference counting
#[derive(Debug, Clone)]
pub struct Frame {
    /// Width in pixels
    pub width: u32,
    /// Height in pixels
    pub height: u32,
    /// Pixel format
    pub format: PixelFormat,
    /// Timestamp in microseconds
    pub pts: i64,
    /// Duration in microseconds
    pub duration: i64,
    /// Whether this is a keyframe
    pub is_keyframe: bool,
    /// Frame data planes (Y, U, V for YUV or R, G, B for RGB)
    pub data: Vec<Arc<[u8]>>,
    /// Stride for each plane
    pub stride: Vec<usize>,
}

impl Frame {
    pub fn new(width: u32, height: u32, format: PixelFormat) -> Self {
        let (num_planes, plane_size) = match format {
            PixelFormat::YUV420P | PixelFormat::YUV420P10 => {
                let size = (width * height * format.bytes_per_pixel() as u32) as usize;
                (3, size)
            },
            PixelFormat::YUV422P | PixelFormat::YUV422P10 => {
                let size = (width * height * format.bytes_per_pixel() as u32 / 2) as usize;
                (3, size)
            },
            PixelFormat::YUV444P | PixelFormat::YUV444P10 => {
                let size = (width * height * format.bytes_per_pixel() as u32 / 3) as usize;
                (3, size)
            },
            PixelFormat::RGB24 | PixelFormat::RGB48 => {
                let size = (width * height * format.bytes_per_pixel() as u32) as usize;
                (1, size)
            },
            PixelFormat::GRAY8 | PixelFormat::GRAY16 => {
                let size = (width * height * format.bytes_per_pixel() as u32) as usize;
                (1, size)
            },
        };
        
        let data: Vec<Arc<[u8]>> = (0..num_planes)
            .map(|_| vec![0u8; plane_size].into())
            .collect();
        
        let stride: Vec<usize> = (0..num_planes)
            .map(|i| {
                if i == 0 {
                    width as usize * format.bytes_per_pixel()
                } else {
                    match format {
                        PixelFormat::YUV420P | PixelFormat::YUV420P10 => width as usize / 2,
                        PixelFormat::YUV422P | PixelFormat::YUV422P10 => width as usize / 2,
                        _ => width as usize,
                    }
                }
            })
            .collect();
        
        Frame {
            width,
            height,
            format,
            pts: 0,
            duration: 0,
            is_keyframe: false,
            data,
            stride,
        }
    }
    
    /// Get mutable reference to plane data (requires unique reference)
    pub fn plane_mut(&mut self, plane: usize) -> Option<&mut [u8]> {
        self.data.get_mut(plane).and_then(|arc| Arc::get_mut(arc))
    }
}

/// Audio frame structure
#[derive(Debug, Clone)]
pub struct AudioFrame {
    /// Number of samples per channel
    pub num_samples: usize,
    /// Number of channels
    pub channels: u8,
    /// Sample format
    pub format: SampleFormat,
    /// Sample rate in Hz
    pub sample_rate: u32,
    /// Timestamp in microseconds
    pub pts: i64,
    /// Duration in microseconds
    pub duration: i64,
    /// Interleaved sample data
    pub data: Arc<[u8]>,
}

impl AudioFrame {
    pub fn new(num_samples: usize, channels: u8, format: SampleFormat, sample_rate: u32) -> Self {
        let size = num_samples * channels as usize * format.bytes_per_sample();
        AudioFrame {
            num_samples,
            channels,
            format,
            sample_rate,
            pts: 0,
            duration: (num_samples as f64 / sample_rate as f64 * 1_000_000.0) as i64,
            data: vec![0u8; size].into(),
        }
    }
    
    /// Get mutable reference to sample data
    pub fn data_mut(&mut self) -> Option<&mut [u8]> {
        Arc::get_mut(&mut self.data)
    }
}

/// Color space information
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorSpace {
    BT601,
    BT709,
    BT2020,
    SMPTE170M,
    FCC,
    SRGB,
}

/// Transfer characteristics (gamma)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferCharacteristic {
    BT1886,
    SRGB,
    PQ,      // HDR10, Dolby Vision
    HLG,     // Hybrid Log-Gamma
    Linear,
}

/// Mastering display metadata for HDR
#[derive(Debug, Clone, Copy)]
pub struct MasteringDisplayMetadata {
    pub primaries: [(u16, u16); 3], // RGB primaries as (x, y) * 50000
    pub white_point: (u16, u16),    // White point as (x, y) * 50000
    pub max_luminance: u32,         // cd/m² * 10000
    pub min_luminance: u32,         // cd/m² * 10000
}

/// Content light level metadata
#[derive(Debug, Clone, Copy)]
pub struct ContentLightLevel {
    pub max_cll: u16,   // Max Content Light Level (cd/m²)
    pub max_fall: u16,  // Max Frame Average Light Level (cd/m²)
}

/// Region of Interest for adaptive bitrate allocation
#[derive(Debug, Clone)]
pub struct ROI {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    /// Weight from 0.0 (skip) to 2.0 (extra quality)
    pub weight: f32,
}

/// Motion vector structure
#[derive(Debug, Clone, Copy, Default)]
pub struct MotionVector {
    pub x: i16,
    pub y: i16,
    pub reference_index: u8,
    pub weight: i16, // For weighted prediction
}

/// Block partition type for flexible coding
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockPartition {
    Square(u8),      // 8x8, 16x16, 32x32, 64x64
    RectHorizontal(u8, u8), // width, height
    RectVertical(u8, u8),
    QuadSplit(u8),   // Split into 4 sub-blocks
    BinarySplit(u8, bool), // Split horizontally (true) or vertically
    TernarySplit(u8, bool),
}

/// SIMD acceleration level detected at runtime
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SimdLevel {
    None,
    SSE2,
    SSSE3,
    SSE41,
    SSE42,
    AVX,
    AVX2,
    AVX512,
    NEON, // ARM
}

impl SimdLevel {
    /// Detect the current CPU's SIMD capabilities
    #[inline]
    pub fn detect() -> Self {
        #[cfg(target_arch = "x86_64")]
        {
            if is_x86_feature_detected!("avx512f") {
                SimdLevel::AVX512
            } else if is_x86_feature_detected!("avx2") {
                SimdLevel::AVX2
            } else if is_x86_feature_detected!("avx") {
                SimdLevel::AVX
            } else if is_x86_feature_detected!("sse4.2") {
                SimdLevel::SSE42
            } else if is_x86_feature_detected!("sse4.1") {
                SimdLevel::SSE41
            } else if is_x86_feature_detected!("ssse3") {
                SimdLevel::SSSE3
            } else if is_x86_feature_detected!("sse2") {
                SimdLevel::SSE2
            } else {
                SimdLevel::None
            }
        }
        #[cfg(target_arch = "aarch64")]
        {
            SimdLevel::NEON
        }
        #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
        {
            SimdLevel::None
        }
    }
}

/// Thread pool configuration
#[derive(Debug, Clone)]
pub struct ThreadPoolConfig {
    pub num_threads: usize,
    pub stack_size: usize,
}

impl Default for ThreadPoolConfig {
    fn default() -> Self {
        ThreadPoolConfig {
            num_threads: num_cpus::get(),
            stack_size: 2 * 1024 * 1024, // 2MB
        }
    }
}

// Helper module for CPU detection
mod cpus {
    pub fn get() -> usize {
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_frame_creation() {
        let frame = Frame::new(1920, 1080, PixelFormat::YUV420P);
        assert_eq!(frame.width, 1920);
        assert_eq!(frame.height, 1080);
        assert_eq!(frame.format, PixelFormat::YUV420P);
        assert_eq!(frame.data.len(), 3); // YUV has 3 planes
    }
    
    #[test]
    fn test_audio_frame_creation() {
        let frame = AudioFrame::new(1024, 2, SampleFormat::I16, 48000);
        assert_eq!(frame.num_samples, 1024);
        assert_eq!(frame.channels, 2);
        assert_eq!(frame.sample_rate, 48000);
    }
    
    #[test]
    fn test_simd_detection() {
        let level = SimdLevel::detect();
        println!("Detected SIMD level: {:?}", level);
        // At minimum should work on any architecture
        assert!(level >= SimdLevel::None);
    }
}
