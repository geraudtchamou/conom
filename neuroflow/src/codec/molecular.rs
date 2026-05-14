//! Molecular Dynamics Codec (MolFlow)
//!
//! Inspired by chemistry and molecular physics:
//! - **Atoms**: Pixels are treated as atoms with specific "element" properties (color/intensity).
//! - **Bonds**: Edges between similar pixels form chemical bonds. Strong bonds = high correlation.
//! - **Potential Energy**: The difference between predicted and actual pixel values is modeled as potential energy.
//! - **Minimization**: Compression seeks the lowest energy state (most stable configuration) using gradient descent concepts.

use crate::common::error::Result;
use crate::core::entropy::RangeCoder;

/// Represents a chemical element type for a pixel cluster
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Element {
    Hydrogen, // Very common, low value (dark)
    Carbon,   // Common, mid value
    Oxygen,   // Less common, bright
    Nitrogen, // Specific textures
    Noble,    // Rare, extreme values (highlights/shadows)
}

impl Element {
    pub fn from_intensity(val: u8) -> Self {
        match val {
            0..=50 => Element::Hydrogen,
            51..=150 => Element::Carbon,
            151..=200 => Element::Oxygen,
            201..=240 => Element::Nitrogen,
            _ => Element::Noble,
        }
    }

    pub fn atomic_mass(&self) -> f32 {
        // Metaphorical mass used for weighting prediction
        match self {
            Element::Hydrogen => 1.0,
            Element::Carbon => 12.0,
            Element::Oxygen => 16.0,
            Element::Nitrogen => 14.0,
            Element::Noble => 20.0,
        }
    }
}

/// A molecule is a connected component of similar pixels
#[derive(Debug)]
pub struct Molecule {
    pub centroid_x: f32,
    pub centroid_y: f32,
    pub element: Element,
    pub atom_count: usize,
    pub bond_energy: f32, // Variance within the molecule
}

/// Configuration for Molecular Dynamics Codec
#[derive(Debug, Clone)]
pub struct MolConfig {
    pub bond_threshold: f32,      // Max distance to form a bond
    pub energy_minimization_steps: u32,
    pub periodic_boundary: bool,  // Treat image edges as connected (toroidal)
}

impl Default for MolConfig {
    fn default() -> Self {
        Self {
            bond_threshold: 2.0,
            energy_minimization_steps: 10,
            periodic_boundary: false,
        }
    }
}

pub struct MolecularCodec {
    config: MolConfig,
    molecules: Vec<Molecule>,
}

impl MolecularCodec {
    pub fn new(config: MolConfig) -> Self {
        Self {
            config,
            molecules: Vec::new(),
        }
    }

    /// Analyze the frame and group pixels into molecules
    pub fn analyze_frame(&mut self, pixels: &[u8], width: usize, height: usize) {
        self.molecules.clear();
        let mut visited = vec![false; width * height];

        for y in 0..height {
            for x in 0..width {
                let idx = y * width + x;
                if visited[idx] {
                    continue;
                }

                // Start a new molecule (Breadth-First Search)
                let seed_val = pixels[idx];
                let seed_element = Element::from_intensity(seed_val);
                
                let mut queue = vec![(x, y)];
                let mut atoms = Vec::new();
                let mut total_x = 0usize;
                let mut total_y = 0usize;
                let mut variance_sum = 0.0f32;

                visited[idx] = true;

                while let Some((cx, cy)) = queue.pop() {
                    atoms.push((cx, cy));
                    total_x += cx;
                    total_y += cy;

                    // Check neighbors (4-connectivity)
                    let neighbors = [
                        (cx.wrapping_sub(1), cy),
                        (cx + 1, cy),
                        (cx, cy.wrapping_sub(1)),
                        (cx, cy + 1),
                    ];

                    for (nx, ny) in neighbors.iter() {
                        if *nx >= width || *ny >= height {
                            continue;
                        }
                        let n_idx = *ny * width + *nx;
                        if visited[n_idx] {
                            continue;
                        }

                        let neighbor_val = pixels[n_idx];
                        let neighbor_elem = Element::from_intensity(neighbor_val);

                        // Bond formation rule: Same element or adjacent intensity
                        if neighbor_elem == seed_element || (neighbor_val as i16 - seed_val as i16).abs() <= self.config.bond_threshold as i16 {
                            visited[n_idx] = true;
                            queue.push((*nx, *ny));
                            
                            // Calculate bond energy (variance contribution)
                            let diff = (neighbor_val as f32 - seed_val as f32).powi(2);
                            variance_sum += diff;
                        }
                    }
                }

                if !atoms.is_empty() {
                    self.molecules.push(Molecule {
                        centroid_x: total_x as f32 / atoms.len() as f32,
                        centroid_y: total_y as f32 / atoms.len() as f32,
                        element: seed_element,
                        atom_count: atoms.len(),
                        bond_energy: variance_sum / atoms.len() as f32,
                    });
                }
            }
        }
    }

    /// Encode the molecular structure
    pub fn encode_structure(&self, writer: &mut Vec<u8>) -> Result<()> {
        let mut coder = RangeCoder::new(writer);
        
        // Encode number of molecules
        coder.encode_symbol(self.molecules.len() as u32, 32)?;

        for mol in &self.molecules {
            // Encode Element Type (3 bits enough for 5 types)
            let elem_code = match mol.element {
                Element::Hydrogen => 0,
                Element::Carbon => 1,
                Element::Oxygen => 2,
                Element::Nitrogen => 3,
                Element::Noble => 4,
            };
            coder.encode_symbol(elem_code, 3)?;

            // Encode Centroid (relative coordinates could be better)
            // Simplified: encode as fixed point
            let cx_bits = (mol.centroid_x * 100.0) as u32;
            let cy_bits = (mol.centroid_y * 100.0) as u32;
            coder.encode_symbol(cx_bits, 16)?;
            coder.encode_symbol(cy_bits, 16)?;

            // Encode Atom Count (Run-Length like)
            coder.encode_symbol((mol.atom_count - 1) as u32, 24)?; // -1 because count >= 1

            // Encode Bond Energy (Quantized)
            let energy_q = (mol.bond_energy * 10.0) as u32;
            coder.encode_symbol(energy_q, 12)?;
        }

        coder.finish()?;
        Ok(())
    }

    /// Decode the structure and reconstruct a simplified frame
    pub fn decode_structure(&self, data: &[u8], width: usize, height: usize) -> Result<Vec<u8>> {
        let mut coder = RangeCoder::new_reader(data);
        let mut frame = vec![0u8; width * height];

        let mol_count = coder.decode_symbol(32)? as usize;

        for _ in 0..mol_count {
            let elem_code = coder.decode_symbol(3)?;
            let element = match elem_code {
                0 => Element::Hydrogen,
                1 => Element::Carbon,
                2 => Element::Oxygen,
                3 => Element::Nitrogen,
                _ => Element::Noble,
            };

            let cx_bits = coder.decode_symbol(16)?;
            let cy_bits = coder.decode_symbol(16)?;
            let cx = (cx_bits as f32) / 100.0;
            let cy = (cy_bits as f32) / 100.0;

            let atom_count = (coder.decode_symbol(24)? + 1) as usize;
            let _energy_q = coder.decode_symbol(12)?;

            // Reconstruct: Draw a blob at the centroid
            // In a real codec, we would store residuals for exact reconstruction
            let base_val = match element {
                Element::Hydrogen => 25,
                Element::Carbon => 100,
                Element::Oxygen => 175,
                Element::Nitrogen => 220,
                Element::Noble => 255,
            };

            let radius = ((atom_count as f32 / std::f32::consts::PI).sqrt()) as usize;
            
            for dy in 0..radius {
                for dx in 0..radius {
                    let px = (cx as usize).saturating_sub(radius/2) + dx;
                    let py = (cy as usize).saturating_sub(radius/2) + dy;
                    
                    if px < width && py < height {
                        // Simple circular fill
                        let dist_sq = (px as f32 - cx).powi(2) + (py as f32 - cy).powi(2);
                        if dist_sq < (radius as f32).powi(2) {
                            frame[py * width + px] = base_val;
                        }
                    }
                }
            }
        }

        Ok(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_element_classification() {
        assert_eq!(Element::from_intensity(10), Element::Hydrogen);
        assert_eq!(Element::from_intensity(100), Element::Carbon);
        assert_eq!(Element::from_intensity(180), Element::Oxygen);
        assert_eq!(Element::from_intensity(250), Element::Noble);
    }

    #[test]
    fn test_molecule_formation() {
        let mut codec = MolecularCodec::new(MolConfig::default());
        // Create a simple 4x4 block of same intensity
        let pixels = vec![100u8; 16];
        
        codec.analyze_frame(&pixels, 4, 4);
        
        assert_eq!(codec.molecules.len(), 1);
        assert_eq!(codec.molecules[0].atom_count, 16);
        assert_eq!(codec.molecules[0].element, Element::Carbon);
        assert_eq!(codec.molecules[0].bond_energy, 0.0); // No variance
    }
}
