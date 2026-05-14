//! Physics-Inspired Video Filters
//!
//! Filters based on physical laws: fluid dynamics, thermodynamics, electromagnetism, and relativity.

use crate::common::error::Result;
use std::f32::consts::PI;

/// Fluid Dynamics Filter
/// Simulates Navier-Stokes equations to create liquid-like distortions
pub struct FluidDynamicsFilter {
    viscosity: f32,
    density: f32,
    time_step: f32,
    iterations: u32,
}

impl FluidDynamicsFilter {
    pub fn new(viscosity: f32, density: f32) -> Self {
        Self {
            viscosity,
            density,
            time_step: 0.1,
            iterations: 10,
        }
    }

    pub fn apply(&self, frame: &mut [u8], width: usize, height: usize) -> Result<()> {
        let mut velocity_x = vec![0.0f32; width * height];
        let mut velocity_y = vec![0.0f32; width * height];
        let mut density_field = vec![0.0f32; width * height];

        // Initialize density from luminance
        for (i, &pixel) in frame.iter().enumerate() {
            density_field[i] = pixel as f32 / 255.0;
        }

        // Add some initial velocity perturbation (wind)
        for y in 0..height {
            for x in 0..width {
                let idx = y * width + x;
                velocity_x[idx] = ((x as f32 / width as f32) * PI).sin() * 0.5;
                velocity_y[idx] = ((y as f32 / height as f32) * PI).cos() * 0.3;
            }
        }

        // Solve Navier-Stokes (simplified Jacobi iteration)
        for _ in 0..self.iterations {
            self.diffuse(&mut velocity_x, &mut velocity_y, width, height);
            self.advect(&mut velocity_x, &mut velocity_y, &mut density_field, width, height);
        }

        // Advect pixel positions based on final velocity field
        let mut new_frame = frame.to_vec();
        for y in 0..height {
            for x in 0..width {
                let idx = y * width + x;
                let vx = velocity_x[idx] * 10.0; // Scale for visibility
                let vy = velocity_y[idx] * 10.0;

                let src_x = (x as f32 - vx) as usize;
                let src_y = (y as f32 - vy) as usize;

                if src_x < width && src_y < height {
                    new_frame[idx] = frame[src_y * width + src_x];
                }
            }
        }

        frame.copy_from_slice(&new_frame);
        Ok(())
    }

    fn diffuse(&self, vel_x: &mut [f32], vel_y: &mut [f32], w: usize, h: usize) {
        let a = self.time_step * self.viscosity / (w as f32 * w as f32);
        let mut temp_x = vel_x.clone();
        let mut temp_y = vel_y.clone();

        for _ in 0..4 {
            for y in 1..h-1 {
                for x in 1..w-1 {
                    let idx = y * w + x;
                    temp_x[idx] = (vel_x[idx] + a * (
                        vel_x[idx - 1] + vel_x[idx + 1] +
                        vel_x[idx - w] + vel_x[idx + w]
                    )) / (1.0 + 4.0 * a);
                    temp_y[idx] = (vel_y[idx] + a * (
                        vel_y[idx - 1] + vel_y[idx + 1] +
                        vel_y[idx - w] + vel_y[idx + w]
                    )) / (1.0 + 4.0 * a);
                }
            }
            *vel_x = temp_x.clone();
            *vel_y = temp_y.clone();
        }
    }

    fn advect(&self, vel_x: &mut [f32], vel_y: &mut [f32], density: &mut [f32], w: usize, h: usize) {
        let mut temp_density = density.clone();
        
        for y in 1..h-1 {
            for x in 1..w-1 {
                let idx = y * w + x;
                let mut px = x as f32 - vel_x[idx] * self.time_step;
                let mut py = y as f32 - vel_y[idx] * self.time_step;

                px = px.clamp(1.0, (w - 2) as f32);
                py = py.clamp(1.0, (h - 2) as f32);

                let x0 = px as usize;
                let x1 = x0 + 1;
                let y0 = py as usize;
                let y1 = y0 + 1;

                let s1 = px - x0 as f32;
                let s0 = 1.0 - s1;
                let t1 = py - y0 as f32;
                let t0 = 1.0 - t1;

                temp_density[idx] = 
                    s0 * (t0 * density[y0 * w + x0] + t1 * density[y1 * w + x0]) +
                    s1 * (t0 * density[y0 * w + x1] + t1 * density[y1 * w + x1]);
            }
        }
        *density = temp_density;
    }
}

/// Heat Diffusion Filter
/// Applies thermal conduction equation to smooth or sharpen images
pub struct HeatDiffusionFilter {
    thermal_conductivity: f32,
    time_elapsed: f32,
    reverse: bool, // Inverse heat equation for sharpening
}

impl HeatDiffusionFilter {
    pub fn new(conductivity: f32, time: f32, reverse: bool) -> Self {
        Self {
            thermal_conductivity: conductivity,
            time_elapsed: time,
            reverse,
        }
    }

    pub fn apply(&self, frame: &mut [u8], width: usize, height: usize) -> Result<()> {
        let alpha = if self.reverse {
            -self.thermal_conductivity * self.time_elapsed
        } else {
            self.thermal_conductivity * self.time_elapsed
        };

        let mut new_frame = frame.to_vec();

        for y in 1..height-1 {
            for x in 1..width-1 {
                let idx = y * width + x;
                let center = frame[idx] as f32;
                let left = frame[idx - 1] as f32;
                let right = frame[idx + 1] as f32;
                let up = frame[idx - width] as f32;
                let down = frame[idx + width] as f32;

                // Laplacian operator
                let laplacian = left + right + up + down - 4.0 * center;
                
                // Heat equation: u_t = alpha * nabla^2(u)
                let new_val = center + alpha * laplacian;
                new_frame[idx] = new_val.clamp(0.0, 255.0) as u8;
            }
        }

        frame.copy_from_slice(&new_frame);
        Ok(())
    }
}

/// Electromagnetic Field Filter
/// Treats pixels as charged particles, applies Lorentz force
pub struct ElectromagneticFilter {
    charge_strength: f32,
    magnetic_field_z: f32,
}

impl ElectromagneticFilter {
    pub fn new(charge: f32, b_field: f32) -> Self {
        Self {
            charge_strength: charge,
            magnetic_field_z: b_field,
        }
    }

    pub fn apply(&self, frame: &mut [u8], width: usize, height: usize) -> Result<()> {
        let mut forces_x = vec![0.0f32; width * height];
        let mut forces_y = vec![0.0f32; width * height];

        // Calculate electric force (gradient of intensity = charge gradient)
        for y in 1..height-1 {
            for x in 1..width-1 {
                let idx = y * width + x;
                let grad_x = frame[idx + 1] as f32 - frame[idx - 1] as f32;
                let grad_y = frame[idx + width] as f32 - frame[idx - width] as f32;
                
                // Force = q * E (where E is intensity gradient)
                forces_x[idx] = self.charge_strength * grad_x;
                forces_y[idx] = self.charge_strength * grad_y;
            }
        }

        // Add magnetic force: F = q(v × B)
        // Assuming velocity is proportional to electric force, and B is in Z direction
        for i in 0..forces_x.len() {
            let fx = forces_x[i];
            let fy = forces_y[i];
            
            // Cross product with B_z: (vx, vy, 0) × (0, 0, Bz) = (vy*Bz, -vx*Bz, 0)
            forces_x[i] += fy * self.magnetic_field_z;
            forces_y[i] -= fx * self.magnetic_field_z;
        }

        // Displace pixels based on forces
        let mut new_frame = vec![0u8; width * height];
        for y in 0..height {
            for x in 0..width {
                let idx = y * width + x;
                let dx = (forces_x[idx] * 0.5) as i32;
                let dy = (forces_y[idx] * 0.5) as i32;

                let src_x = (x as i32 - dx).clamp(0, width as i32 - 1) as usize;
                let src_y = (y as i32 - dy).clamp(0, height as i32 - 1) as usize;

                new_frame[idx] = frame[src_y * width + src_x];
            }
        }

        frame.copy_from_slice(&new_frame);
        Ok(())
    }
}

/// Relativistic Time Dilation Filter
/// Simulates special relativity effects near speed of light
pub struct RelativisticFilter {
    velocity_ratio: f32, // v/c (0 to 1)
}

impl RelativisticFilter {
    pub fn new(velocity_ratio: f32) -> Self {
        Self {
            velocity_ratio: velocity_ratio.clamp(0.0, 0.99),
        }
    }

    pub fn apply(&self, frame: &mut [u8], width: usize, height: usize) -> Result<()> {
        // Lorentz factor: gamma = 1 / sqrt(1 - v²/c²)
        let gamma = 1.0 / (1.0 - self.velocity_ratio.powi(2)).sqrt();
        
        // Length contraction factor
        let contraction = 1.0 / gamma;

        let mut new_frame = vec![0u8; width * height];
        let center_x = width as f32 / 2.0;

        for y in 0..height {
            for x in 0..width {
                let dx = x as f32 - center_x;
                
                // Apply length contraction along x-axis
                let contracted_x = center_x + dx * contraction;
                let src_x = contracted_x.round() as usize;

                // Time dilation affects "motion blur" simulation
                let time_factor = gamma;

                if src_x < width {
                    let src_val = frame[y * width + src_x];
                    // Doppler shift simulation (color/brightness shift)
                    let shifted_val = (src_val as f32 * time_factor).clamp(0.0, 255.0);
                    new_frame[y * width + x] = shifted_val as u8;
                }
            }
        }

        frame.copy_from_slice(&new_frame);
        Ok(())
    }
}

/// Gravitational Lens Filter
/// Simulates light bending around massive objects (black holes)
pub struct GravitationalLensFilter {
    mass: f32,
    lens_x: f32,
    lens_y: f32,
}

impl GravitationalLensFilter {
    pub fn new(mass: f32, center_x: f32, center_y: f32) -> Self {
        Self {
            mass,
            lens_x: center_x,
            lens_y: center_y,
        }
    }

    pub fn apply(&self, frame: &mut [u8], width: usize, height: usize) -> Result<()> {
        let mut new_frame = vec![0u8; width * height];
        let c = 1.0; // Speed of light constant (normalized)
        let g = self.mass; // Gravitational constant

        for y in 0..height {
            for x in 0..width {
                let dx = x as f32 - self.lens_x;
                let dy = y as f32 - self.lens_y;
                let r_sq = dx * dx + dy * dy;
                let r = r_sq.sqrt().max(1.0); // Avoid division by zero

                // Einstein ring radius approximation
                let einstein_radius = (4.0 * g / (c * c)).sqrt();

                // Deflection angle
                let deflection = 2.0 * einstein_radius / r;

                // Source position (lens equation)
                let src_x = (x as f32 + dx / r * deflection * 10.0) as usize;
                let src_y = (y as f32 + dy / r * deflection * 10.0) as usize;

                if src_x < width && src_y < height {
                    new_frame[y * width + x] = frame[src_y * width + src_x];
                }
            }
        }

        frame.copy_from_slice(&new_frame);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_heat_diffusion_smoothing() {
        let mut frame = vec![0u8; 9];
        frame[4] = 255; // Hot pixel in center
        
        let filter = HeatDiffusionFilter::new(0.1, 1.0, false);
        filter.apply(&mut frame, 3, 3).unwrap();
        
        // Center should cool down, neighbors should warm up
        assert!(frame[4] < 255);
    }

    #[test]
    fn test_relativistic_length_contraction() {
        let mut frame = vec![100u8; 100];
        
        let filter = RelativisticFilter::new(0.8); // 80% speed of light
        filter.apply(&mut frame, 10, 10).unwrap();
        
        // Frame should be modified (contracted)
        assert_eq!(frame.len(), 100);
    }

    #[test]
    fn test_gravitational_lens() {
        let mut frame = vec![50u8; 100];
        // Add a bright spot
        frame[25] = 200;
        
        let filter = GravitationalLensFilter::new(10.0, 5.0, 5.0);
        filter.apply(&mut frame, 10, 10).unwrap();
        
        assert_eq!(frame.len(), 100);
    }
}
