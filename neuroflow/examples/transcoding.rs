//! NeuroFlow Transcoding Example
use neuroflow::{FilterGraph};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("NeuroFlow Transcoding Example");
    
    let filter_desc = "scale=w=1920:h=1080";
    let graph = FilterGraph::parse(filter_desc)?;
    println!("Created filter graph: {}", filter_desc);
    
    Ok(())
}
