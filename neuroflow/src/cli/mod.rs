//! Command-line interface (ffmpeg-like)

use std::path::PathBuf;

/// Main CLI application for NeuroFlow
#[derive(Debug, Clone)]
pub struct NeuroFlowCLI {
    pub input: Option<PathBuf>,
    pub output: Option<PathBuf>,
    pub video_codec: String,
    pub audio_codec: String,
    pub preset: String,
    pub crf: Option<f32>,
    pub lossless: bool,
    pub benchmark: bool,
}

impl NeuroFlowCLI {
    /// Create a new CLI instance with defaults
    pub fn new() -> Self {
        Self {
            input: None,
            output: None,
            video_codec: "neuroflow".to_string(),
            audio_codec: "neuroflow".to_string(),
            preset: "medium".to_string(),
            crf: None,
            lossless: false,
            benchmark: false,
        }
    }
    
    /// Parse command line arguments
    pub fn parse(args: &[String]) -> Result<Self, String> {
        let mut cli = Self::new();
        let mut i = 0;
        
        while i < args.len() {
            match args[i].as_str() {
                "-i" | "--input" => {
                    if i + 1 < args.len() {
                        cli.input = Some(PathBuf::from(&args[i + 1]));
                        i += 2;
                    } else {
                        return Err("Missing input file".to_string());
                    }
                }
                "-c:v" => {
                    if i + 1 < args.len() {
                        cli.video_codec = args[i + 1].clone();
                        i += 2;
                    }
                }
                "-c:a" => {
                    if i + 1 < args.len() {
                        cli.audio_codec = args[i + 1].clone();
                        i += 2;
                    }
                }
                "-crf" => {
                    if i + 1 < args.len() {
                        cli.crf = args[i + 1].parse().ok();
                        i += 2;
                    }
                }
                "-benchmark" => {
                    cli.benchmark = true;
                    i += 1;
                }
                _ => {
                    if !args[i].starts_with('-') && cli.output.is_none() {
                        cli.output = Some(PathBuf::from(&args[i]));
                    }
                    i += 1;
                }
            }
        }
        
        Ok(cli)
    }
    
    /// Run the CLI operation
    pub fn run(&self) -> Result<(), String> {
        println!("NeuroFlow v{}", env!("CARGO_PKG_VERSION"));
        
        if let Some(ref input) = self.input {
            println!("Input: {:?}", input);
        }
        if let Some(ref output) = self.output {
            println!("Output: {:?}", output);
        }
        
        println!("Video codec: {}", self.video_codec);
        println!("Audio codec: {}", self.audio_codec);
        
        Ok(())
    }
}

impl Default for NeuroFlowCLI {
    fn default() -> Self {
        Self::new()
    }
}
