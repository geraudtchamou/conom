//! Chemistry-Inspired Audio Filters
//!
//! Filters based on chemical principles: reaction-diffusion, crystallization, polymerization, and catalysis.

use crate::common::error::Result;
use std::f32::consts::PI;

/// Reaction-Diffusion Audio Filter
/// Simulates Belousov-Zhabotinsky chemical reactions to create oscillating patterns
pub struct ReactionDiffusionFilter {
    feed_rate: f32,      // Rate at which reactants are fed
    kill_rate: f32,      // Rate at which reactants are removed
    diffusion_a: f32,    // Diffusion rate of species A
    diffusion_b: f32,    // Diffusion rate of species B
    iterations: usize,
}

impl ReactionDiffusionFilter {
    pub fn new(feed: f32, kill: f32) -> Self {
        Self {
            feed_rate: feed,
            kill_rate: kill,
            diffusion_a: 1.0,
            diffusion_b: 0.5,
            iterations: 50,
        }
    }

    /// Apply reaction-diffusion to audio spectrum visualization or direct sample manipulation
    pub fn apply_to_spectrum(&self, spectrum: &mut [f32]) -> Result<()> {
        let n = spectrum.len();
        if n < 3 {
            return Ok(());
        }

        // Treat spectrum as 1D reaction-diffusion system
        // Species A = magnitude, Species B = phase derivative
        let mut species_a = spectrum.to_vec();
        let mut species_b = vec![0.5f32; n]; // Initial B concentration

        for _ in 0..self.iterations {
            let mut new_a = species_a.clone();
            let mut new_b = species_b.clone();

            for i in 1..n-1 {
                let a = species_a[i];
                let b = species_b[i];

                // Laplacian (diffusion)
                let lap_a = species_a[i-1] - 2.0 * a + species_a[i+1];
                let lap_b = species_b[i-1] - 2.0 * b + species_b[i+1];

                // Reaction term (Gray-Scott model)
                let reaction = a * b * b;

                // Update equations
                new_a[i] = a + self.diffusion_a * lap_a - reaction + self.feed_rate * (1.0 - a);
                new_b[i] = b + self.diffusion_b * lap_b + reaction - (self.kill_rate + self.feed_rate) * b;

                // Clamp to valid range
                new_a[i] = new_a[i].clamp(0.0, 1.0);
                new_b[i] = new_b[i].clamp(0.0, 1.0);
            }

            species_a = new_a;
            species_b = new_b;
        }

        // Map species A back to spectrum magnitudes
        for i in 0..n {
            spectrum[i] = species_a[i];
        }

        Ok(())
    }

    /// Apply to raw audio samples for granular texture synthesis
    pub fn apply_to_samples(&self, samples: &mut [f32], sample_rate: u32) -> Result<()> {
        let window_size = (sample_rate / 100) as usize; // 10ms windows
        let mut output = samples.to_vec();

        for window_start in (0..samples.len()).step_by(window_size) {
            let window_end = (window_start + window_size).min(samples.len());
            let window = &samples[window_start..window_end];

            // Calculate average "concentration" in window
            let avg_conc: f32 = window.iter().map(|s| s.abs()).sum::<f32>() / window.len() as f32;

            // Apply reaction dynamics
            let reaction_factor = 1.0 + (avg_conc * self.feed_rate - self.kill_rate).tanh();

            for (i, sample) in window.iter().enumerate() {
                let idx = window_start + i;
                output[idx] = sample * reaction_factor;
            }
        }

        *samples = output;
        Ok(())
    }
}

/// Crystallization Filter
/// Simulates crystal growth patterns to create structured harmonics
pub struct CrystallizationFilter {
    nucleation_rate: f32,
    growth_velocity: f32,
    anisotropy: f32,
}

impl CrystallizationFilter {
    pub fn new(nucleation: f32, velocity: f32, anisotropy: f32) -> Self {
        Self {
            nucleation_rate: nucleation,
            growth_velocity: velocity,
            anisotropy,
        }
    }

    /// Create harmonic structure based on crystal lattice patterns
    pub fn apply(&self, samples: &mut [f32], sample_rate: u32, channels: usize) -> Result<()> {
        let total_samples = samples.len();
        let frame_size = (sample_rate / 50) as usize; // 20ms frames

        // Simulate crystal growth in frequency domain
        let mut crystal_phase = 0.0f32;
        let mut crystal_frequency = 440.0f32; // Start at A4

        for frame_start in (0..total_samples).step_by(frame_size) {
            let frame_end = (frame_start + frame_size).min(total_samples);
            
            // Nucleation: randomly start new crystal grains (harmonics)
            if (frame_start as f32 / total_samples as f32).sin() * self.nucleation_rate > 0.5 {
                crystal_frequency *= 1.5; // Perfect fifth interval
            }

            // Growth: propagate crystal structure
            crystal_phase += crystal_frequency / sample_rate as f32 * 2.0 * PI;
            
            // Anisotropic growth affects different channels differently
            let channel_factor = if channels > 1 {
                1.0 + self.anisotropy * ((frame_start % channels) as f32 / channels as f32)
            } else {
                1.0
            };

            // Apply crystal wave to samples
            for i in frame_start..frame_end {
                let crystal_wave = (crystal_phase * channel_factor).sin() * 0.1;
                samples[i] = samples[i] * 0.9 + crystal_wave * 0.1;
            }
        }

        Ok(())
    }
}

/// Polymerization Filter
/// Chains audio samples together like monomers forming polymers
pub struct PolymerizationFilter {
    chain_length: usize,
    cross_link_density: f32,
    branching_probability: f32,
}

impl PolymerizationFilter {
    pub fn new(chain_len: usize, cross_link: f32, branching: f32) -> Self {
        Self {
            chain_length: chain_len,
            cross_link_density: cross_link,
            branching_probability: branching,
        }
    }

    /// Link samples together to create sustained tones from transients
    pub fn apply(&self, samples: &mut [f32]) -> Result<()> {
        let mut output = vec![0.0f32; samples.len()];
        
        for i in 0..samples.len() {
            // Initiate polymer chain
            let mut chain_sum = samples[i];
            let mut chain_count = 1;

            // Extend chain forward
            for j in 1..self.chain_length {
                if i + j < samples.len() {
                    // Branching creates multiple connections
                    if (i + j) % (1.0 / self.branching_probability.max(0.001)) as usize != 0 {
                        chain_sum += samples[i + j];
                        chain_count += 1;
                    }
                }
            }

            // Cross-link with previous chains
            if i >= self.chain_length && self.cross_link_density > 0.0 {
                let cross_link_sample = output[i - self.chain_length];
                chain_sum += cross_link_sample * self.cross_link_density;
            }

            output[i] = chain_sum / chain_count as f32;
        }

        *samples = output;
        Ok(())
    }
}

/// Catalytic Converter Filter
/// Accelerates specific frequency transformations (like chemical catalysts)
pub struct CatalyticFilter {
    activation_energy: f32,
    catalyst_concentration: f32,
    target_frequency: f32,
    bandwidth: f32,
}

impl CatalyticFilter {
    pub fn new(activation: f32, concentration: f32, target_freq: f32, bw: f32) -> Self {
        Self {
            activation_energy: activation,
            catalyst_concentration: concentration,
            target_frequency: target_freq,
            bandwidth: bw,
        }
    }

    /// Apply catalytic enhancement to specific frequency bands
    pub fn apply(&self, samples: &mut [f32], sample_rate: u32) -> Result<()> {
        // Simple resonant filter simulating catalytic action
        let normalized_freq = self.target_frequency / sample_rate as f32;
        let q_factor = self.target_frequency / self.bandwidth;
        
        // Arrhenius equation for reaction rate: k = A * exp(-Ea/RT)
        // Here we use it to determine filter gain
        let reaction_rate = self.catalyst_concentration * 
            (-self.activation_energy / (normalized_energy(normalized_freq))).exp();

        let mut delayed_1 = 0.0f32;
        let mut delayed_2 = 0.0f32;

        for sample in samples.iter_mut() {
            // Resonant filter (biquad-like)
            let input = *sample;
            let output = input + reaction_rate * (delayed_1 * 2.0 * normalized_freq.cos() - delayed_2);
            
            delayed_2 = delayed_1;
            delayed_1 = output.clamp(-1.0, 1.0);
            
            *sample = output;
        }

        Ok(())
    }
}

fn normalized_energy(freq: f32) -> f32 {
    // Mock function for activation energy calculation
    (freq * 1000.0).max(0.001)
}

/// Enzyme Kinetics Filter (Michaelis-Menten)
/// Models saturation behavior in audio compression/limiting
pub struct EnzymeKineticsFilter {
    vmax: f32,      // Maximum reaction rate
    km: f32,        // Michaelis constant (half-saturation point)
    inhibition: f32, // Competitive inhibition factor
}

impl EnzymeKineticsFilter {
    pub fn new(vmax: f32, km: f32, inhibition: f32) -> Self {
        Self {
            vmax,
            km,
            inhibition,
        }
    }

    /// Apply Michaelis-Menten saturation curve to audio
    pub fn apply(&self, samples: &mut [f32]) -> Result<()> {
        for sample in samples.iter_mut() {
            let substrate = sample.abs();
            
            // Michaelis-Menten equation with competitive inhibition:
            // v = (Vmax * [S]) / (Km * (1 + [I]/Ki) + [S])
            let effective_km = self.km * (1.0 + self.inhibition);
            let reaction_velocity = (self.vmax * substrate) / (effective_km + substrate);
            
            // Apply saturation while preserving sign
            let sign = sample.signum();
            *sample = sign * reaction_velocity;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_reaction_diffusion_spectrum() {
        let mut spectrum = vec![0.5f32; 64];
        let filter = ReactionDiffusionFilter::new(0.05, 0.06);
        
        filter.apply_to_spectrum(&mut spectrum).unwrap();
        
        // Spectrum should be modified but remain bounded
        for &val in &spectrum {
            assert!(val >= 0.0 && val <= 1.0);
        }
    }

    #[test]
    fn test_crystallization_harmonics() {
        let mut samples = vec![0.0f32; 48000]; // 1 second at 48kHz
        let filter = CrystallizationFilter::new(0.1, 0.5, 0.2);
        
        filter.apply(&mut samples, 48000, 1).unwrap();
        
        // Should have added some structure
        let rms: f32 = samples.iter().map(|s| s * s).sum::<f32>().sqrt() / samples.len() as f32;
        assert!(rms > 0.0);
    }

    #[test]
    fn test_enzyme_kinetics_saturation() {
        let mut samples = vec![-1.0f32, -0.5, 0.0, 0.5, 1.0];
        let filter = EnzymeKineticsFilter::new(1.0, 0.5, 0.0);
        
        filter.apply(&mut samples).unwrap();
        
        // Check saturation behavior: output should be less than input for large values
        assert!(samples[4].abs() < 1.0); // 1.0 should be compressed
        assert!(samples[0].abs() < 1.0); // -1.0 should be compressed
    }

    #[test]
    fn test_polymerization_chaining() {
        let mut samples = vec![1.0f32, 0.0, 0.0, 0.0, 0.0];
        let filter = PolymerizationFilter::new(3, 0.5, 0.1);
        
        filter.apply(&mut samples).unwrap();
        
        // Chain should spread the impulse
        assert!(samples[0] > 0.0);
        assert!(samples[1] > 0.0 || samples[2] > 0.0);
    }
}
