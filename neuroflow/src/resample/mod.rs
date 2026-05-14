//! Resampling, scaling, and pixel format conversion

use crate::common::{Frame, AudioFrame, Result, Error, PixelFormat, SampleFormat};

/// Video scaler with multiple algorithms
pub struct VideoScaler {
    algorithm: ScaleAlgorithm,
    src_width: u32,
    src_height: u32,
    dst_width: u32,
    dst_height: u32,
}

#[derive(Debug, Clone, Copy)]
pub enum ScaleAlgorithm {
    Nearest,
    Bilinear,
    Bicubic,
    Lanczos(u32), // taps
    Spline,
}

impl VideoScaler {
    pub fn new(
        src_width: u32,
        src_height: u32,
        dst_width: u32,
        dst_height: u32,
        algorithm: ScaleAlgorithm,
    ) -> Self {
        VideoScaler {
            algorithm,
            src_width,
            src_height,
            dst_width,
            dst_height,
        }
    }
    
    /// Scale a frame to the target dimensions
    pub fn scale(&self, input: &Frame) -> Result<Frame> {
        let mut output = Frame::new(self.dst_width, self.dst_height, input.format);
        output.pts = input.pts;
        output.duration = input.duration;
        
        match self.algorithm {
            ScaleAlgorithm::Nearest => self.scale_nearest(input, &mut output)?,
            ScaleAlgorithm::Bilinear => self.scale_bilinear(input, &mut output)?,
            ScaleAlgorithm::Lanczos(taps) => self.scale_lanczos(input, &mut output, taps)?,
            _ => self.scale_bilinear(input, &mut output)?, // Default to bilinear
        }
        
        Ok(output)
    }
    
    fn scale_nearest(&self, input: &Frame, output: &mut Frame) -> Result<()> {
        let scale_x = input.width as f32 / output.width as f32;
        let scale_y = input.height as f32 / output.height as f32;
        
        for (plane_idx, (src_plane, dst_plane)) in input.data.iter().zip(output.data.iter_mut()).enumerate() {
            let src_stride = input.stride.get(plane_idx).copied().unwrap_or(input.width as usize);
            let dst_stride = output.stride.get(plane_idx).copied().unwrap_or(output.width as usize);
            
            let src_data = src_plane.as_ref();
            
            // Get mutable reference to destination
            if let Some(dst_data) = crate::common::Arc::get_mut(output.data.get_mut(plane_idx).unwrap()) {
                for y in 0..output.height {
                    for x in 0..output.width {
                        let src_x = ((x as f32 * scale_x) as u32).min(input.width - 1);
                        let src_y = ((y as f32 * scale_y) as u32).min(input.height - 1);
                        
                        let src_idx = (src_y as usize * src_stride) + src_x as usize;
                        let dst_idx = (y as usize * dst_stride) + x as usize;
                        
                        if src_idx < src_data.len() && dst_idx < dst_data.len() {
                            dst_data[dst_idx] = src_data[src_idx];
                        }
                    }
                }
            }
        }
        
        Ok(())
    }
    
    fn scale_bilinear(&self, input: &Frame, output: &mut Frame) -> Result<()> {
        let scale_x = input.width as f32 / output.width as f32;
        let scale_y = input.height as f32 / output.height as f32;
        
        for (plane_idx, (src_plane, dst_plane)) in input.data.iter().zip(output.data.iter_mut()).enumerate() {
            let src_stride = input.stride.get(plane_idx).copied().unwrap_or(input.width as usize);
            let dst_stride = output.stride.get(plane_idx).copied().unwrap_or(output.width as usize);
            
            let src_data = src_plane.as_ref();
            
            if let Some(dst_data) = crate::common::Arc::get_mut(output.data.get_mut(plane_idx).unwrap()) {
                for y in 0..output.height {
                    for x in 0..output.width {
                        let src_x_f = x as f32 * scale_x;
                        let src_y_f = y as f32 * scale_y;
                        
                        let x0 = src_x_f.floor() as u32;
                        let y0 = src_y_f.floor() as u32;
                        let x1 = (x0 + 1).min(input.width - 1);
                        let y1 = (y0 + 1).min(input.height - 1);
                        
                        let fx = src_x_f - x0 as f32;
                        let fy = src_y_f - y0 as f32;
                        
                        // Sample four corners
                        let idx00 = (y0 as usize * src_stride) + x0 as usize;
                        let idx01 = (y0 as usize * src_stride) + x1 as usize;
                        let idx10 = (y1 as usize * src_stride) + x0 as usize;
                        let idx11 = (y1 as usize * src_stride) + x1 as usize;
                        
                        let v00 = src_data.get(idx00).copied().unwrap_or(0) as f32;
                        let v01 = src_data.get(idx01).copied().unwrap_or(0) as f32;
                        let v10 = src_data.get(idx10).copied().unwrap_or(0) as f32;
                        let v11 = src_data.get(idx11).copied().unwrap_or(0) as f32;
                        
                        // Bilinear interpolation
                        let top = v00 * (1.0 - fx) + v01 * fx;
                        let bottom = v10 * (1.0 - fx) + v11 * fx;
                        let value = (top * (1.0 - fy) + bottom * fy) as u8;
                        
                        let dst_idx = (y as usize * dst_stride) + x as usize;
                        if dst_idx < dst_data.len() {
                            dst_data[dst_idx] = value;
                        }
                    }
                }
            }
        }
        
        Ok(())
    }
    
    fn scale_lanczos(&self, input: &Frame, output: &mut Frame, taps: u32) -> Result<()> {
        // Simplified Lanczos - production would implement full kernel
        self.scale_bilinear(input, output)
    }
}

/// Audio resampler
pub struct AudioResampler {
    src_sample_rate: u32,
    dst_sample_rate: u32,
    src_channels: u8,
    dst_channels: u8,
    algorithm: ResampleAlgorithm,
}

#[derive(Debug, Clone, Copy)]
pub enum ResampleAlgorithm {
    Linear,
    Cubic,
    Sinc,
    Soxr, // High quality
}

impl AudioResampler {
    pub fn new(
        src_sample_rate: u32,
        dst_sample_rate: u32,
        src_channels: u8,
        dst_channels: u8,
    ) -> Self {
        AudioResampler {
            src_sample_rate,
            dst_sample_rate,
            src_channels,
            dst_channels,
            algorithm: ResampleAlgorithm::Linear,
        }
    }
    
    pub fn with_algorithm(self, algorithm: ResampleAlgorithm) -> Self {
        AudioResampler { algorithm, ..self }
    }
    
    /// Resample audio frame
    pub fn resample(&self, input: &AudioFrame) -> Result<AudioFrame> {
        if self.src_sample_rate == self.dst_sample_rate && self.src_channels == self.dst_channels {
            return Ok(input.clone());
        }
        
        let num_output_samples = (input.num_samples as f64 * self.dst_sample_rate as f64 / self.src_sample_rate as f64) as usize;
        let mut output = AudioFrame::new(num_output_samples, self.dst_channels, input.format, self.dst_sample_rate);
        output.pts = input.pts;
        
        match self.algorithm {
            ResampleAlgorithm::Linear => self.resample_linear(input, &mut output)?,
            _ => self.resample_linear(input, &mut output)?, // Default to linear
        }
        
        Ok(output)
    }
    
    fn resample_linear(&self, input: &AudioFrame, output: &mut AudioFrame) -> Result<()> {
        let ratio = self.src_sample_rate as f32 / self.dst_sample_rate as f32;
        
        let src_data = input.data.as_ref();
        let bytes_per_sample = input.format.bytes_per_sample();
        
        if let Some(dst_data) = output.data_mut() {
            for out_idx in 0..output.num_samples {
                let src_idx_f = out_idx as f32 * ratio;
                let src_idx = src_idx_f.floor() as usize;
                let frac = src_idx_f - src_idx.floor();
                
                for ch in 0..self.dst_channels.min(self.src_channels) as usize {
                    let src_offset = src_idx * self.src_channels as usize + ch;
                    let src_offset_next = (src_idx + 1) * self.src_channels as usize + ch;
                    let dst_offset = out_idx * self.dst_channels as usize + ch;
                    
                    if src_offset * bytes_per_sample < src_data.len() {
                        let dst_byte_offset = dst_offset * bytes_per_sample;
                        
                        match input.format {
                            SampleFormat::F32 => {
                                let s0 = f32::from_le_bytes([
                                    src_data[src_offset * 4],
                                    src_data[src_offset * 4 + 1],
                                    src_data[src_offset * 4 + 2],
                                    src_data[src_offset * 4 + 3],
                                ]);
                                let s1 = if src_offset_next * 4 < src_data.len() {
                                    f32::from_le_bytes([
                                        src_data[src_offset_next * 4],
                                        src_data[src_offset_next * 4 + 1],
                                        src_data[src_offset_next * 4 + 2],
                                        src_data[src_offset_next * 4 + 3],
                                    ])
                                } else {
                                    s0
                                };
                                
                                let interpolated = s0 * (1.0 - frac) + s1 * frac;
                                dst_data[dst_byte_offset..dst_byte_offset + 4]
                                    .copy_from_slice(&interpolated.to_le_bytes());
                            },
                            SampleFormat::I16 => {
                                let s0 = i16::from_le_bytes([
                                    src_data[src_offset * 2],
                                    src_data[src_offset * 2 + 1],
                                ]) as f32;
                                let s1 = if src_offset_next * 2 < src_data.len() {
                                    i16::from_le_bytes([
                                        src_data[src_offset_next * 2],
                                        src_data[src_offset_next * 2 + 1],
                                    ]) as f32
                                } else {
                                    s0
                                };
                                
                                let interpolated = (s0 * (1.0 - frac) + s1 * frac) as i16;
                                dst_data[dst_byte_offset..dst_byte_offset + 2]
                                    .copy_from_slice(&interpolated.to_le_bytes());
                            },
                            _ => {},
                        }
                    }
                }
            }
        }
        
        Ok(())
    }
}

/// Pixel format converter
pub struct PixelFormatConverter {
    src_format: PixelFormat,
    dst_format: PixelFormat,
}

impl PixelFormatConverter {
    pub fn new(src_format: PixelFormat, dst_format: PixelFormat) -> Self {
        PixelFormatConverter {
            src_format,
            dst_format,
        }
    }
    
    /// Convert frame between pixel formats
    pub fn convert(&self, input: &Frame) -> Result<Frame> {
        if self.src_format == self.dst_format {
            return Ok(input.clone());
        }
        
        let mut output = Frame::new(input.width, input.height, self.dst_format);
        output.pts = input.pts;
        
        // Handle common conversions
        match (self.src_format, self.dst_format) {
            (PixelFormat::YUV420P, PixelFormat::RGB24) => {
                self.yuv420p_to_rgb24(input, &mut output)?;
            },
            (PixelFormat::RGB24, PixelFormat::YUV420P) => {
                self.rgb24_to_yuv420p(input, &mut output)?;
            },
            (PixelFormat::GRAY8, PixelFormat::RGB24) => {
                self.gray_to_rgb(input, &mut output)?;
            },
            _ => {
                return Err(Error::NotImplemented(format!(
                    "Conversion from {:?} to {:?} not implemented",
                    self.src_format, self.dst_format
                )));
            },
        }
        
        Ok(output)
    }
    
    fn yuv420p_to_rgb24(&self, input: &Frame, output: &mut Frame) -> Result<()> {
        if input.data.len() < 3 || output.data.is_empty() {
            return Err(Error::Encoding("Invalid plane count".into()));
        }
        
        let y_plane = input.data[0].as_ref();
        let u_plane = input.data[1].as_ref();
        let v_plane = input.data[2].as_ref();
        let rgb_data = output.data.get_mut(0).unwrap();
        
        let width = input.width as usize;
        let height = input.height as usize;
        
        if let Some(rgb_slice) = crate::common::Arc::get_mut(rgb_data) {
            for y in 0..height {
                for x in 0..width {
                    let y_idx = y * width + x;
                    let u_idx = (y / 2) * (width / 2) + (x / 2);
                    let v_idx = (y / 2) * (width / 2) + (x / 2);
                    
                    let y_val = y_plane.get(y_idx).copied().unwrap_or(0) as f32;
                    let u_val = u_plane.get(u_idx).copied().unwrap_or(128) as f32 - 128.0;
                    let v_val = v_plane.get(v_idx).copied().unwrap_or(128) as f32 - 128.0;
                    
                    // YUV to RGB conversion (BT.601)
                    let r = ((y_val + 1.402 * v_val).clamp(0.0, 255.0) as u8);
                    let g = ((y_val - 0.344136 * u_val - 0.714136 * v_val).clamp(0.0, 255.0) as u8);
                    let b = ((y_val + 1.772 * u_val).clamp(0.0, 255.0) as u8);
                    
                    let rgb_idx = y_idx * 3;
                    if rgb_idx + 2 < rgb_slice.len() {
                        rgb_slice[rgb_idx] = r;
                        rgb_slice[rgb_idx + 1] = g;
                        rgb_slice[rgb_idx + 2] = b;
                    }
                }
            }
        }
        
        Ok(())
    }
    
    fn rgb24_to_yuv420p(&self, input: &Frame, output: &mut Frame) -> Result<()> {
        if input.data.is_empty() || output.data.len() < 3 {
            return Err(Error::Encoding("Invalid plane count".into()));
        }
        
        let rgb_data = input.data[0].as_ref();
        let y_plane = output.data.get_mut(0).unwrap();
        let u_plane = output.data.get_mut(1).unwrap();
        let v_plane = output.data.get_mut(2).unwrap();
        
        let width = input.width as usize;
        let height = input.height as usize;
        
        if let Some(y_data) = crate::common::Arc::get_mut(y_plane) {
            if let Some(u_data) = crate::common::Arc::get_mut(u_plane) {
                if let Some(v_data) = crate::common::Arc::get_mut(v_plane) {
                    for y in 0..height {
                        for x in 0..width {
                            let rgb_idx = (y * width + x) * 3;
                            
                            let r = rgb_data.get(rgb_idx).copied().unwrap_or(0) as f32;
                            let g = rgb_data.get(rgb_idx + 1).copied().unwrap_or(0) as f32;
                            let b = rgb_data.get(rgb_idx + 2).copied().unwrap_or(0) as f32;
                            
                            // RGB to YUV conversion (BT.601)
                            let y_val = (0.299 * r + 0.587 * g + 0.114 * b) as u8;
                            let u_val = ((-0.14713 * r - 0.28886 * g + 0.436 * b + 128.0).clamp(0.0, 255.0) as u8);
                            let v_val = ((0.615 * r - 0.51499 * g - 0.10001 * b + 128.0).clamp(0.0, 255.0) as u8);
                            
                            let y_idx = y * width + x;
                            if y_idx < y_data.len() {
                                y_data[y_idx] = y_val;
                            }
                            
                            // Subsample U and V for 4:2:0
                            if x % 2 == 0 && y % 2 == 0 {
                                let uv_x = x / 2;
                                let uv_y = y / 2;
                                let uv_idx = uv_y * (width / 2) + uv_x;
                                
                                if uv_idx < u_data.len() {
                                    u_data[uv_idx] = u_val;
                                    v_data[uv_idx] = v_val;
                                }
                            }
                        }
                    }
                }
            }
        }
        
        Ok(())
    }
    
    fn gray_to_rgb(&self, input: &Frame, output: &mut Frame) -> Result<()> {
        if input.data.is_empty() || output.data.is_empty() {
            return Err(Error::Encoding("Invalid plane count".into()));
        }
        
        let gray_data = input.data[0].as_ref();
        let rgb_data = output.data.get_mut(0).unwrap();
        
        if let Some(rgb_slice) = crate::common::Arc::get_mut(rgb_data) {
            for (i, &gray) in gray_data.iter().enumerate() {
                let rgb_idx = i * 3;
                if rgb_idx + 2 < rgb_slice.len() {
                    rgb_slice[rgb_idx] = gray;
                    rgb_slice[rgb_idx + 1] = gray;
                    rgb_slice[rgb_idx + 2] = gray;
                }
            }
        }
        
        Ok(())
    }
}

/// Channel mixer for audio
pub struct ChannelMixer {
    src_channels: u8,
    dst_channels: u8,
    matrix: Vec<f32>,
}

impl ChannelMixer {
    pub fn new(src_channels: u8, dst_channels: u8) -> Self {
        // Initialize with identity or common downmix matrices
        let matrix = Self::default_matrix(src_channels, dst_channels);
        ChannelMixer {
            src_channels,
            dst_channels,
            matrix,
        }
    }
    
    fn default_matrix(src: u8, dst: u8) -> Vec<f32> {
        let mut matrix = vec![0.0; (src * dst) as usize];
        
        if src == 2 && dst == 1 {
            // Stereo to mono downmix
            matrix[0] = 0.5;
            matrix[1] = 0.5;
        } else if src == 1 && dst == 2 {
            // Mono to stereo
            matrix[0] = 1.0;
            matrix[2] = 1.0;
        } else {
            // Identity for matching channels
            for i in 0..src.min(dst) {
                matrix[(i * dst + i) as usize] = 1.0;
            }
        }
        
        matrix
    }
    
    pub fn mix(&self, input: &AudioFrame) -> Result<AudioFrame> {
        if self.src_channels == self.dst_channels {
            return Ok(input.clone());
        }
        
        let mut output = AudioFrame::new(
            input.num_samples,
            self.dst_channels,
            input.format,
            input.sample_rate,
        );
        output.pts = input.pts;
        
        // Apply channel mixing
        let src_data = input.data.as_ref();
        let bytes_per_sample = input.format.bytes_per_sample();
        
        if let Some(dst_data) = output.data_mut() {
            for sample_idx in 0..input.num_samples {
                for dst_ch in 0..self.dst_channels as usize {
                    let mut mixed = 0.0f32;
                    
                    for src_ch in 0..self.src_channels as usize {
                        let src_offset = sample_idx * self.src_channels as usize + src_ch;
                        let matrix_idx = (src_ch * self.dst_channels as usize + dst_ch) as usize;
                        let weight = self.matrix.get(matrix_idx).copied().unwrap_or(0.0);
                        
                        if src_offset * bytes_per_sample < src_data.len() {
                            let sample = match input.format {
                                SampleFormat::F32 => {
                                    let offset = src_offset * 4;
                                    f32::from_le_bytes([
                                        src_data[offset],
                                        src_data[offset + 1],
                                        src_data[offset + 2],
                                        src_data[offset + 3],
                                    ])
                                },
                                SampleFormat::I16 => {
                                    let offset = src_offset * 2;
                                    i16::from_le_bytes([src_data[offset], src_data[offset + 1]]) as f32
                                },
                                _ => 0.0,
                            };
                            mixed += sample * weight;
                        }
                    }
                    
                    let dst_offset = sample_idx * self.dst_channels as usize + dst_ch;
                    let dst_byte_offset = dst_offset * bytes_per_sample;
                    
                    match input.format {
                        SampleFormat::F32 => {
                            dst_data[dst_byte_offset..dst_byte_offset + 4]
                                .copy_from_slice(&mixed.to_le_bytes());
                        },
                        SampleFormat::I16 => {
                            let val = mixed.clamp(-32768.0, 32767.0) as i16;
                            dst_data[dst_byte_offset..dst_byte_offset + 2]
                                .copy_from_slice(&val.to_le_bytes());
                        },
                        _ => {},
                    }
                }
            }
        }
        
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_video_scaler() {
        let input = Frame::new(1920, 1080, PixelFormat::GRAY8);
        let scaler = VideoScaler::new(1920, 1080, 960, 540, ScaleAlgorithm::Bilinear);
        
        let output = scaler.scale(&input).unwrap();
        assert_eq!(output.width, 960);
        assert_eq!(output.height, 540);
    }
    
    #[test]
    fn test_audio_resampler() {
        let input = AudioFrame::new(1024, 2, SampleFormat::F32, 48000);
        let resampler = AudioResampler::new(48000, 44100, 2, 2);
        
        let output = resampler.resample(&input).unwrap();
        assert_eq!(output.sample_rate, 44100);
    }
    
    #[test]
    fn test_channel_mixer() {
        let input = AudioFrame::new(1024, 2, SampleFormat::I16, 48000);
        let mixer = ChannelMixer::new(2, 1);
        
        let output = mixer.mix(&input).unwrap();
        assert_eq!(output.channels, 1);
    }
}
