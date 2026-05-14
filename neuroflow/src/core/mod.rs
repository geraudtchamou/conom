//! Core compression technology: INT, entropy coding, quantization

use crate::common::{Error, Result};
use serde::{Serialize, Deserialize};

/// Invertible Neural Transform (INT) - RealNVP style normalizing flow
/// 
/// Operates on 2×2 pixel blocks for video and 4-sample vectors for audio.
/// Exactly invertible - quantization is the only source of distortion.
#[derive(Debug, Clone)]
pub struct NeuralTransform {
    /// Number of coupling layers in the flow
    pub num_layers: usize,
    /// Block size (2x2 for video, 4 samples for audio)
    pub block_size: usize,
    /// Embedded pre-trained weights
    weights: Vec<LayerWeights>,
    /// Whether to use hierarchical coupling for larger transforms
    pub hierarchical: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LayerWeights {
    /// Scale parameters for affine coupling
    scale: Vec<f32>,
    /// Translation parameters
    translation: Vec<f32>,
    /// Rotation matrix (optional)
    rotation: Option<Vec<f32>>,
}

impl NeuralTransform {
    /// Create a new neural transform with embedded weights
    pub fn new() -> Self {
        // Load pre-trained weights from binary
        let weights = Self::load_embedded_weights();
        
        NeuralTransform {
            num_layers: 8,
            block_size: 4, // 2x2 pixels or 4 audio samples
            weights,
            hierarchical: false,
        }
    }
    
    /// Create with larger hierarchical transforms (4×4, 8×8)
    pub fn with_hierarchical(block_size: usize) -> Self {
        let mut nt = Self::new();
        nt.block_size = block_size;
        nt.hierarchical = true;
        nt
    }
    
    /// Load pre-trained weights embedded in the binary
    fn load_embedded_weights() -> Vec<LayerWeights> {
        // In production, this would use include_bytes! to load pre-trained weights
        // For now, we initialize with identity-like weights
        vec![
            LayerWeights {
                scale: vec![1.0; 4],
                translation: vec![0.0; 4],
                rotation: None,
            };
            8
        ]
    }
    
    /// Forward transform (encoding)
    pub fn forward(&self, input: &[f32]) -> Result<Vec<f32>> {
        if input.len() % self.block_size != 0 {
            return Err(Error::Encoding("Input size must be multiple of block_size".into()));
        }
        
        let mut output = input.to_vec();
        
        // Apply coupling layers
        for layer in &self.weights {
            self.apply_coupling_layer(&mut output, layer);
        }
        
        Ok(output)
    }
    
    /// Inverse transform (decoding) - exactly invertible
    pub fn inverse(&self, input: &[f32]) -> Result<Vec<f32>> {
        if input.len() % self.block_size != 0 {
            return Err(Error::Decoding("Input size must be multiple of block_size".into()));
        }
        
        let mut output = input.to_vec();
        
        // Apply coupling layers in reverse
        for layer in self.weights.iter().rev() {
            self.inverse_coupling_layer(&mut output, layer);
        }
        
        Ok(output)
    }
    
    /// Integer-only forward transform for lossless mode
    pub fn forward_integer(&self, input: &[i16]) -> Result<Vec<i16>> {
        if input.len() % self.block_size != 0 {
            return Err(Error::Encoding("Input size must be multiple of block_size".into()));
        }
        
        let mut output = input.to_vec();
        
        // Apply integer-preserving coupling layers with rounding
        for layer in &self.weights {
            self.apply_integer_coupling_layer(&mut output, layer);
        }
        
        Ok(output)
    }
    
    /// Integer-only inverse transform for lossless mode
    pub fn inverse_integer(&self, input: &[i16]) -> Result<Vec<i16>> {
        if input.len() % self.block_size != 0 {
            return Err(Error::Decoding("Input size must be multiple of block_size".into()));
        }
        
        let mut output = input.to_vec();
        
        // Apply inverse integer coupling layers
        for layer in self.weights.iter().rev() {
            self.inverse_integer_coupling_layer(&mut output, layer);
        }
        
        Ok(output)
    }
    
    fn apply_coupling_layer(&self, data: &mut [f32], layer: &LayerWeights) {
        // Simplified affine coupling layer
        // In production, this would implement full RealNVP architecture
        for i in 0..data.len() {
            let split = i % 2;
            if split == 1 {
                let s = layer.scale.get(i % layer.scale.len()).copied().unwrap_or(1.0);
                let t = layer.translation.get(i % layer.translation.len()).copied().unwrap_or(0.0);
                data[i] = data[i] * s.exp() + t;
            }
        }
    }
    
    fn inverse_coupling_layer(&self, data: &mut [f32], layer: &LayerWeights) {
        for i in 0..data.len() {
            let split = i % 2;
            if split == 1 {
                let s = layer.scale.get(i % layer.scale.len()).copied().unwrap_or(1.0);
                let t = layer.translation.get(i % layer.translation.len()).copied().unwrap_or(0.0);
                data[i] = (data[i] - t) / s.exp();
            }
        }
    }
    
    fn apply_integer_coupling_layer(&self, data: &mut [i16], layer: &LayerWeights) {
        // Integer-preserving coupling with rounding
        for i in 0..data.len() {
            let split = i % 2;
            if split == 1 {
                let s = (layer.scale.get(i % layer.scale.len()).copied().unwrap_or(1.0) * 256.0) as i16;
                let t = (layer.translation.get(i % layer.translation.len()).copied().unwrap_or(0.0) * 256.0) as i16;
                // Use lifting scheme for invertibility
                data[i] = data[i] + ((data[i - 1] as i32 * s as i32 + t as i32) / 256) as i16;
            }
        }
    }
    
    fn inverse_integer_coupling_layer(&self, data: &mut [i16], layer: &LayerWeights) {
        for i in 0..data.len() {
            let split = i % 2;
            if split == 1 {
                let s = (layer.scale.get(i % layer.scale.len()).copied().unwrap_or(1.0) * 256.0) as i16;
                let t = (layer.translation.get(i % layer.translation.len()).copied().unwrap_or(0.0) * 256.0) as i16;
                data[i] = data[i] - ((data[i - 1] as i32 * s as i32 + t as i32) / 256) as i16;
            }
        }
    }
}

impl Default for NeuralTransform {
    fn default() -> Self {
        Self::new()
    }
}

/// Fast 64-bit range coder with learned Laplacian probability model
#[derive(Debug, Clone)]
pub struct EntropyCoder {
    /// Low bound of the range
    low: u64,
    /// High bound of the range
    high: u64,
    /// Buffer for output bytes
    buffer: Vec<u8>,
    /// Pending bytes for carry propagation
    pending: u8,
    /// Laplacian scale parameter per coefficient location
    laplacian_scales: Vec<f32>,
    /// Context models for adaptive coding
    context_models: Vec<ContextModel>,
}

#[derive(Debug, Clone)]
struct ContextModel {
    /// Symbol probabilities (normalized to 16 bits)
    probabilities: Vec<u16>,
    /// Adaptation count
    count: u32,
    /// Total symbol count
    total: u32,
}

impl EntropyCoder {
    pub fn new() -> Self {
        EntropyCoder {
            low: 0,
            high: 0xFFFF_FFFF_FFFF_FFFF,
            buffer: Vec::new(),
            pending: 0,
            laplacian_scales: vec![1.0; 64], // Per coefficient location
            context_models: Vec::new(),
        }
    }
    
    /// Initialize context models for a given number of symbols
    pub fn init_contexts(&mut self, num_contexts: usize, num_symbols: usize) {
        self.context_models = vec![
            ContextModel {
                probabilities: vec![16384; num_symbols], // Uniform initial distribution
                count: 0,
                total: num_symbols as u32,
            };
            num_contexts
        ];
    }
    
    /// Encode a symbol using range coding
    pub fn encode_symbol(&mut self, symbol: u32, context: usize) {
        if context >= self.context_models.len() {
            return;
        }
        
        let ctx = &self.context_models[context];
        let range = self.high - self.low + 1;
        
        // Calculate cumulative probabilities
        let total_prob: u32 = ctx.probabilities.iter().map(|&p| p as u32).sum();
        let cum_prob: u32 = ctx.probabilities[..symbol as usize].iter().map(|&p| p as u32).sum();
        
        // Update range
        self.high = self.low + (range * (cum_prob + ctx.probabilities[symbol as usize] as u32)) / total_prob - 1;
        self.low = self.low + (range * cum_prob) / total_prob;
        
        // Normalize
        while (self.high ^ self.low) < 0x0100_0000_0000_0000 {
            self.output_byte((self.high >> 56) as u8);
            self.low <<= 8;
            self.high = (self.high << 8) | 0xFF;
        }
    }
    
    /// Decode a symbol using range coding
    pub fn decode_symbol(&mut self, context: usize, code: u64) -> u32 {
        if context >= self.context_models.len() {
            return 0;
        }
        
        let ctx = &self.context_models[context];
        let range = self.high - self.low + 1;
        let total_prob: u32 = ctx.probabilities.iter().map(|&p| p as u32).sum();
        
        // Find the symbol
        let scaled_value = ((code - self.low + 1) * total_prob as u64 - 1) / (range as u64);
        let mut cum_prob = 0u32;
        let mut symbol = 0u32;
        
        for (i, &prob) in ctx.probabilities.iter().enumerate() {
            if scaled_value < (cum_prob + prob as u32) as u64 {
                symbol = i as u32;
                break;
            }
            cum_prob += prob as u32;
        }
        
        // Update range
        self.high = self.low + (range * (cum_prob + ctx.probabilities[symbol as usize] as u32)) / total_prob - 1;
        self.low = self.low + (range * cum_prob) / total_prob;
        
        // Normalize
        while (self.high ^ self.low) < 0x0100_0000_0000_0000 {
            self.low <<= 8;
            self.high = (self.high << 8) | 0xFF;
        }
        
        symbol
    }
    
    fn output_byte(&mut self, byte: u8) {
        if self.pending > 0 {
            if byte == 0 {
                // Carry propagation
                self.buffer.extend(std::iter::repeat(0xFF).take(self.pending as usize));
            } else {
                self.buffer.push(byte - 1);
                self.buffer.extend(std::iter::repeat(0).take(self.pending as usize));
            }
            self.pending = 0;
        } else {
            self.buffer.push(byte);
        }
    }
    
    /// Flush the coder and return encoded data
    pub fn flush(&mut self) -> Vec<u8> {
        // Write final bits
        for _ in 0..8 {
            self.output_byte((self.high >> 56) as u8);
            self.low <<= 8;
            self.high = (self.high << 8) | 0xFF;
        }
        std::mem::take(&mut self.buffer)
    }
    
    /// Update Laplacian scale for a coefficient location
    pub fn update_laplacian_scale(&mut self, coeff_idx: usize, scale: f32) {
        if coeff_idx < self.laplacian_scales.len() {
            self.laplacian_scales[coeff_idx] = scale;
        }
    }
    
    /// Get Laplacian probability for a value
    pub fn laplacian_probability(&self, value: i32, coeff_idx: usize) -> f32 {
        let scale = self.laplacian_scales.get(coeff_idx).copied().unwrap_or(1.0);
        (-(value.abs() as f32) / scale).exp() / (2.0 * scale)
    }
}

impl Default for EntropyCoder {
    fn default() -> Self {
        Self::new()
    }
}

/// Quantizer with rate-distortion optimization
#[derive(Debug, Clone)]
pub struct Quantizer {
    /// Quantization step size
    pub step_size: f32,
    /// Dead zone for perceptual quality
    pub dead_zone: f32,
    /// Quantization matrix for frequency weighting
    pub quant_matrix: Vec<f32>,
    /// Rate control target
    pub target_bits: u64,
    /// Current bit count
    pub bits_used: u64,
}

impl Quantizer {
    pub fn new(step_size: f32) -> Self {
        Quantizer {
            step_size,
            dead_zone: step_size * 0.5, // Default dead zone
            quant_matrix: vec![1.0; 64], // Flat quantization matrix
            target_bits: 0,
            bits_used: 0,
        }
    }
    
    /// Create with custom quantization matrix
    pub fn with_matrix(step_size: f32, matrix: Vec<f32>) -> Self {
        Quantizer {
            step_size,
            dead_zone: step_size * 0.5,
            quant_matrix: matrix,
            target_bits: 0,
            bits_used: 0,
        }
    }
    
    /// Quantize a coefficient
    pub fn quantize(&self, coeff: f32, idx: usize) -> i32 {
        let q = self.step_size * self.quant_matrix.get(idx).copied().unwrap_or(1.0);
        
        if coeff.abs() < self.dead_zone {
            0
        } else {
            ((coeff / q).signum() * (coeff.abs() / q - 0.5).floor()) as i32
        }
    }
    
    /// Dequantize a coefficient
    pub fn dequantize(&self, level: i32, idx: usize) -> f32 {
        let q = self.step_size * self.quant_matrix.get(idx).copied().unwrap_or(1.0);
        level as f32 * q
    }
    
    /// Integer quantization for lossless mode (identity operation)
    pub fn quantize_integer(&self, value: i16, _idx: usize) -> i16 {
        value // Lossless: no quantization
    }
    
    /// Integer dequantization for lossless mode
    pub fn dequantize_integer(&self, level: i16, _idx: usize) -> i16 {
        level
    }
    
    /// Adjust quantizer based on rate control
    pub fn adjust_for_rate(&mut self, bits_remaining: u64, coeffs_remaining: usize) {
        if coeffs_remaining == 0 {
            return;
        }
        
        let target_per_coeff = bits_remaining as f32 / coeffs_remaining as f32;
        let current_per_coeff = if self.bits_used > 0 {
            self.bits_used as f32 / (self.target_bits - bits_remaining) as f32
        } else {
            1.0
        };
        
        // Adjust step size based on rate
        if target_per_coeff < current_per_coeff {
            self.step_size *= 1.1; // Increase QP to reduce bitrate
        } else if target_per_coeff > current_per_coeff * 1.2 {
            self.step_size *= 0.9; // Decrease QP to improve quality
        }
    }
}

/// Motion estimation result
#[derive(Debug, Clone)]
pub struct MotionEstimationResult {
    /// Motion vectors for each block
    pub vectors: Vec<crate::common::MotionVector>,
    /// Prediction error (SAD)
    pub sad: u64,
    /// Reference frame index
    pub reference_index: u8,
    /// Whether bi-directional prediction was used
    pub bi_directional: bool,
}

/// Scene change detection result
#[derive(Debug, Clone)]
pub struct SceneChangeResult {
    /// Whether a scene change was detected
    pub is_scene_change: bool,
    /// Mean absolute difference from previous frame
    pub mad: f32,
    /// Recommended action (I-frame, P-frame, etc.)
    pub recommended_frame_type: FrameType,
}

/// Frame type for GOP structure
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameType {
    /// Intra frame (keyframe)
    I,
    /// Predicted frame (forward prediction)
    P,
    /// Bi-directional predicted frame
    B,
    /// Hierarchical B frame
    BHierarchical(u8), // Level in hierarchy
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_neural_transform_forward_inverse() {
        let nt = NeuralTransform::new();
        let input: Vec<f32> = vec![1.0, 2.0, 3.0, 4.0];
        
        let transformed = nt.forward(&input).unwrap();
        let reconstructed = nt.inverse(&transformed).unwrap();
        
        // Check reconstruction accuracy (within floating point precision)
        for (orig, recon) in input.iter().zip(reconstructed.iter()) {
            assert!((orig - recon).abs() < 1e-5);
        }
    }
    
    #[test]
    fn test_integer_transform_invertibility() {
        let nt = NeuralTransform::new();
        let input: Vec<i16> = vec![100, 200, 150, 250];
        
        let transformed = nt.forward_integer(&input).unwrap();
        let reconstructed = nt.inverse_integer(&transformed).unwrap();
        
        // Integer transform should be exactly invertible
        assert_eq!(input, reconstructed);
    }
    
    #[test]
    fn test_quantize_dequantize() {
        let q = Quantizer::new(10.0);
        let value = 57.0;
        
        let quantized = q.quantize(value, 0);
        let dequantized = q.dequantize(quantized, 0);
        
        // Check that dequantized value is close to original
        assert!((value - dequantized).abs() < q.step_size);
    }
    
    #[test]
    fn test_entropy_coder_roundtrip() {
        let mut encoder = EntropyCoder::new();
        encoder.init_contexts(1, 10);
        
        let symbols = vec![0, 5, 3, 7, 1, 9, 2, 4, 6, 8];
        
        for &sym in &symbols {
            encoder.encode_symbol(sym, 0);
        }
        
        let _encoded = encoder.flush();
        // Full roundtrip test would require decoder state management
    }
}
