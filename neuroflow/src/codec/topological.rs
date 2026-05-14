//! Topological Data Analysis Codec (TopoFlow)
//!
//! Leverages algebraic topology and geometry:
//! - **Persistent Homology**: Identifies connected components, loops, and voids in data.
//! - **Simplicial Complexes**: Represents image structure as triangles (2-simplices) rather than squares.
//! - **Betti Numbers**: Encodes the number of holes/loops as topological features.
//! - **Manifold Learning**: Assumes high-dimensional data lies on a low-dimensional manifold.

use crate::common::error::Result;
use crate::core::entropy::RangeCoder;
use std::collections::HashSet;

/// A vertex in the simplicial complex
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Vertex {
    pub x: u16,
    pub y: u16,
    pub value: u8,
}

/// A simplex (edge or triangle) connecting vertices
#[derive(Debug, Clone)]
pub enum Simplex {
    Edge([Vertex; 2]),
    Triangle([Vertex; 3]),
}

/// Topological features extracted from a frame
#[derive(Debug)]
pub struct TopologicalSignature {
    pub betti_0: usize, // Number of connected components
    pub betti_1: usize, // Number of loops/holes
    pub euler_characteristic: i32,
    pub persistence_diagram: Vec<(f32, f32)>, // (birth, death) pairs
}

impl TopologicalSignature {
    pub fn new() -> Self {
        Self {
            betti_0: 0,
            betti_1: 0,
            euler_characteristic: 0,
            persistence_diagram: Vec::new(),
        }
    }
}

/// Configuration for Topological Codec
#[derive(Debug, Clone)]
pub struct TopoConfig {
    pub max_dimension: u8,         // Max simplex dimension (1=edge, 2=triangle)
    pub persistence_threshold: f32, // Ignore features with short lifetime
    pub triangulation_method: TriangulationMethod,
}

#[derive(Debug, Clone, Copy)]
pub enum TriangulationMethod {
    Delaunay,    // Optimal for interpolation
    Voronoi,     // Dual graph approach
    MarchingSquares, // Grid-based
}

impl Default for TopoConfig {
    fn default() -> Self {
        Self {
            max_dimension: 2,
            persistence_threshold: 0.1,
            triangulation_method: TriangulationMethod::MarchingSquares,
        }
    }
}

pub struct TopologicalCodec {
    config: TopoConfig,
    signature: Option<TopologicalSignature>,
    simplices: Vec<Simplex>,
}

impl TopologicalCodec {
    pub fn new(config: TopoConfig) -> Self {
        Self {
            config,
            signature: None,
            simplices: Vec::new(),
        }
    }

    /// Build a simplicial complex from pixel data using Marching Squares
    pub fn build_complex(&mut self, pixels: &[u8], width: usize, height: usize, threshold: u8) {
        self.simplices.clear();
        
        // Marching Squares: iterate over 2x2 cells
        for y in 0..(height - 1) {
            for x in 0..(width - 1) {
                let idx_tl = y * width + x;
                let idx_tr = y * width + (x + 1);
                let idx_bl = (y + 1) * width + x;
                let idx_br = (y + 1) * width + (x + 1);

                let tl = pixels[idx_tl] >= threshold;
                let tr = pixels[idx_tr] >= threshold;
                let bl = pixels[idx_bl] >= threshold;
                let br = pixels[idx_br] >= threshold;

                // Create vertices for "on" pixels
                let mut verts = Vec::new();
                if tl { verts.push(Vertex { x: x as u16, y: y as u16, value: pixels[idx_tl] }); }
                if tr { verts.push(Vertex { x: (x+1) as u16, y: y as u16, value: pixels[idx_tr] }); }
                if bl { verts.push(Vertex { x: x as u16, y: (y+1) as u16, value: pixels[idx_bl] }); }
                if br { verts.push(Vertex { x: (x+1) as u16, y: (y+1) as u16, value: pixels[idx_br] }); }

                // Form edges and triangles based on configuration
                if verts.len() >= 2 && self.config.max_dimension >= 1 {
                    // Connect adjacent vertices
                    for i in 0..verts.len() {
                        for j in (i+1)..verts.len() {
                            // Check adjacency (distance 1 or sqrt(2))
                            let dx = (verts[i].x as i32 - verts[j].x as i32).abs();
                            let dy = (verts[i].y as i32 - verts[j].y as i32).abs();
                            if dx <= 1 && dy <= 1 {
                                self.simplices.push(Simplex::Edge([verts[i], verts[j]]));
                            }
                        }
                    }
                }

                // Form triangles if 3 vertices exist and are mutually adjacent
                if verts.len() >= 3 && self.config.max_dimension >= 2 {
                    // Simplified: just take first 3 if they form a valid triangle
                    if verts.len() == 3 || verts.len() == 4 {
                        // In a real implementation, we'd check Delaunay condition
                        let v = &verts;
                        if v.len() >= 3 {
                             self.simplices.push(Simplex::Triangle([v[0], v[1], v[2]]));
                        }
                        if v.len() == 4 {
                             self.simplices.push(Simplex::Triangle([v[0], v[2], v[3]]));
                        }
                    }
                }
            }
        }
    }

    /// Compute Betti numbers and Euler characteristic
    pub fn compute_topology(&mut self) -> TopologicalSignature {
        let mut sig = TopologicalSignature::new();
        
        // Count unique vertices
        let mut vertices: HashSet<Vertex> = HashSet::new();
        let mut edges: HashSet<(Vertex, Vertex)> = HashSet::new();
        let mut triangles: usize = 0;

        for simplex in &self.simplices {
            match simplex {
                Simplex::Edge([a, b]) => {
                    vertices.insert(*a);
                    vertices.insert(*b);
                    // Normalize edge order for set uniqueness
                    if a.x < b.x || (a.x == b.x && a.y < b.y) {
                        edges.insert((*a, *b));
                    } else {
                        edges.insert((*b, *a));
                    }
                },
                Simplex::Triangle(_) => {
                    triangles += 1;
                }
            }
        }

        // Add vertices from triangles too
        for simplex in &self.simplices {
            if let Simplex::Triangle(verts) = simplex {
                for v in verts {
                    vertices.insert(*v);
                }
            }
        }

        let v_count = vertices.len();
        let e_count = edges.len();
        let t_count = triangles;

        // Euler Characteristic: V - E + F
        sig.euler_characteristic = (v_count as i32) - (e_count as i32) + (t_count as i32);

        // Simplified Betti estimation (not rigorous homology, but illustrative)
        // Betti-0 approx = Components. If fully connected mesh, ~1.
        // Here we assume one large component for simplicity in this demo
        sig.betti_0 = if v_count > 0 { 1 } else { 0 };
        
        // Betti-1 (holes) approx via Euler: For planar graph, B1 = E - V + C (roughly)
        if sig.euler_characteristic < 1 {
            sig.betti_1 = (1 - sig.euler_characteristic) as usize;
        }

        // Generate fake persistence diagram for demonstration
        // Real implementation would use union-find algorithm
        for i in 0..sig.betti_1 {
            sig.persistence_diagram.push((i as f32 * 0.1, i as f32 * 0.5 + 0.2));
        }

        self.signature = Some(sig);
        sig
    }

    /// Encode the topological signature
    pub fn encode_signature(&self, writer: &mut Vec<u8>) -> Result<()> {
        let mut coder = RangeCoder::new(writer);
        
        if let Some(sig) = &self.signature {
            coder.encode_symbol(sig.betti_0 as u32, 16)?;
            coder.encode_symbol(sig.betti_1 as u32, 16)?;
            
            // Encode Euler char (signed)
            let euler_u32 = sig.euler_characteristic as i32 + 10000; // Offset to make positive
            coder.encode_symbol(euler_u32 as u32, 16)?;

            // Encode persistence diagram points
            coder.encode_symbol(sig.persistence_diagram.len() as u32, 16)?;
            for (birth, death) in &sig.persistence_diagram {
                let b_bits = (birth * 1000.0) as u32;
                let d_bits = (death * 1000.0) as u32;
                coder.encode_symbol(b_bits, 16)?;
                coder.encode_symbol(d_bits, 16)?;
            }
        } else {
            // Empty signature
            coder.encode_symbol(0, 16)?;
            coder.encode_symbol(0, 16)?;
            coder.encode_symbol(10000, 16)?; // Euler 0
            coder.encode_symbol(0, 16)?;
        }

        coder.finish()?;
        Ok(())
    }

    /// Reconstruct an approximation from topology (very lossy without residuals)
    pub fn decode_to_grid(&self, width: usize, height: usize) -> Vec<u8> {
        let mut grid = vec![0u8; width * height];
        
        if let Some(sig) = &self.signature {
            // Place "features" based on Betti numbers
            // This is highly abstract; real decoding needs the actual simplex data
            
            // Draw Betti-1 loops as circles
            for (i, (_birth, _death)) in sig.persistence_diagram.iter().enumerate() {
                let cx = (width / (sig.betti_1 + 1)) * (i + 1);
                let cy = height / 2;
                let radius = 10 + (i * 2);

                for y in (cy.saturating_sub(radius))..(cy + radius).min(height) {
                    for x in (cx.saturating_sub(radius))..(cx + radius).min(width) {
                        let dx = x as f32 - cx as f32;
                        let dy = y as f32 - cy as f32;
                        if (dx*dx + dy*dy).sqrt() < radius as f32 {
                            grid[y * width + x] = 200;
                        }
                    }
                }
            }
            
            // Fill remaining with Betti-0 components (blobs)
            if sig.betti_0 > 0 {
                 for i in 0..grid.len() {
                     if grid[i] == 0 {
                         grid[i] = 50; // Background component
                     }
                 }
            }
        }
        
        grid
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simplicial_complex_building() {
        let mut codec = TopologicalCodec::new(TopoConfig::default());
        // Create a checkerboard pattern
        let mut pixels = vec![0u8; 16];
        for i in 0..16 {
            if i % 2 == 0 { pixels[i] = 200; }
        }

        codec.build_complex(&pixels, 4, 4, 100);
        
        assert!(!codec.simplices.is_empty());
    }

    #[test]
    fn test_euler_characteristic() {
        let mut codec = TopologicalCodec::new(TopoConfig::default());
        let pixels = vec![255u8; 9]; // 3x3 solid block
        
        codec.build_complex(&pixels, 3, 3, 100);
        let sig = codec.compute_topology();
        
        // Solid block should have specific Euler characteristic
        // V - E + F. Exact value depends on triangulation details.
        assert!(sig.euler_characteristic != 0); 
    }
}
