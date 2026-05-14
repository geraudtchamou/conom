# NeuroFlow Documentation

## Table of Contents

1. [Introduction](#introduction)
2. [Architecture](#architecture)
3. [Installation](#installation)
4. [Command Line Usage](#command-line-usage)
5. [Filter Syntax](#filter-syntax)
6. [Presets and Tuning](#presets-and-tuning)
7. [API Reference](#api-reference)
8. [Examples](#examples)

## Introduction

NeuroFlow is a production-grade multimedia compression framework that unifies cutting-edge neural compression with FFmpeg-style versatility. It features three novel lossless codecs (NLV, POAL, MMLV) that guarantee bit-exact reconstruction.

### Key Features

- **NeuroFlow Base Codec**: Lossy compression with Invertible Neural Transform (INT)
- **NeuroLossless Video (NLV)**: Integer-only invertible transform with temporal prediction
- **Predicted Optimized Audio Lossless (POAL)**: Multi-channel adaptive prediction  
- **Mixed Model Lossless Video (MMLV)**: Block-adaptive spatial/frequency prediction
- **FFmpeg-compatible CLI**: Familiar command-line interface
- **Filter Graph Engine**: Chainable video and audio filters
- **Streaming Support**: HLS/DASH packaging, RTMP/SRT output
- **Hardware Acceleration**: SIMD, GPU offload support

## Architecture

```
neuroflow/
├── core/            # INT, entropy coder, quantisation
├── codec/           # video & audio encoder/decoder (lossy + lossless)
├── format/          # container mux/demux (mkv, mp4)
├── filter/          # filter graph, built-in filters
├── resample/        # scaler, audio resampler, pixel format conversion
├── streaming/       # RTMP, SRT, HLS/DASH muxer
├── cli/             # ffmpeg-like command line interface
└── common/          # SIMD helpers, error types, traits
```

### Core Components

#### Invertible Neural Transform (INT)
- Lightweight normalizing flow (affine coupling layers, RealNVP style)
- Operates on 2×2 pixel blocks (video) and 4 sample audio vectors
- Exactly invertible → quantisation is the only source of distortion
- Pre-trained weights embedded in binary

#### Entropy Coding
- Fast 64-bit range coder with learned Laplacian probability model
- Context adaptive models for motion vectors and side information

#### Motion Compensation
- Dense block-based motion estimation (8×8, half pel, bilinear interpolation)
- Scene change detector and configurable GOP length
- Multi-reference frames (up to 8), bi-directional prediction

## Installation

### From Source

```bash
git clone https://github.com/neuroflow/neuroflow.git
cd neuroflow
cargo build --release
```

### With Features

```bash
# Full feature set including GPU support
cargo build --release --features gpu,streaming

# WASM build for browser
cargo build --release --target wasm32-unknown-unknown --features wasm
```

## Command Line Usage

### Basic Transcoding

```bash
# Lossless video encoding with NLV
neuroflow -i input.mkv -c:v nlv output.nlv

# Lossless audio encoding with POAL
neuroflow -i input.wav -c:a poal output.poal

# CRF encoding
neuroflow -i input.mp4 -crf 23 output.mp4

# ABR encoding
neuroflow -i input.mov -b:v 5M -preset fast output.mp4
```

### Filter Chains

```bash
# Scale and crop
neuroflow -i input.mp4 -vf "scale=w=1920:h=1080,crop=x=0:y=0:w=1920:h=800" output.mp4

# Complex filter graph
neuroflow -i input.mp4 -filter_complex "[0:v]scale=1280:720[bg];[0:v]crop=640:480[fg];[bg][fg]overlay=10:10" output.mp4

# Audio filters
neuroflow -i input.wav -af "volume=0.8,equalizer=f=1000:q=2:g=3" output.wav
```

### Streaming

```bash
# RTMP output
neuroflow -i input.mp4 -c:v neuroflow -c:a neuroflow rtmp://server/live/stream

# HLS packaging
neuroflow -i input.mp4 -f hls -hls_time 4 -hls_list_size 0 output.m3u8
```

### Probe Mode

```bash
# Show stream information
neuroflow -i input.mkv -show_streams

# JSON output
neuroflow -i input.mkv -show_streams -json

# Show frame information
neuroflow -i input.mkv -show_frames
```

### Comparison Mode

```bash
# Compare with source (PSNR, SSIM, VMAF)
neuroflow -i output.mp4 -compare input.mp4
```

## Filter Syntax

### Video Filters

| Filter | Parameters | Description |
|--------|------------|-------------|
| `crop` | x, y, w, h | Crop region |
| `scale` | w, h, mode | Resize (modes: nearest, bilinear, bicubic, lanczos) |
| `transpose` | flip, rotation | Rotate/flip |
| `overlay` | x, y, alpha | Overlay two videos |
| `drawtext` | text, x, y, fontsize, color | Draw text |
| `denoise` | strength | Reduce noise |
| `deinterlace` | mode | Deinterlace (modes: yadif, blend) |

### Audio Filters

| Filter | Parameters | Description |
|--------|------------|-------------|
| `volume` | gain | Adjust volume |
| `equalizer` | f, q, g | Parametric EQ |
| `atempo` | tempo | Change tempo |
| `aresample` | rate, channels | Resample audio |
| `aformat` | sample_fmts | Change sample format |

### Filter Graph Examples

```
# Simple chain
scale=w=1920:h=1080,crop=x=0:y=0:w=1920:h=800

# With labels
[in]scale=w=1280:h=720[scaled];[scaled]crop=w=1280:h=540[out]

# Branching
[in]split[a][b];[a]scale=w=640:h=360[small];[b]scale=w=1920:h=1080[large]
```

## Presets and Tuning

### Speed Presets

| Preset | Description | Use Case |
|--------|-------------|----------|
| `ultrafast` | Minimal compression | Live streaming, real-time |
| `fast` | Quick encoding | Quick previews |
| `medium` | Balanced (default) | General purpose |
| `slow` | Better compression | Archive, distribution |
| `veryslow` | Maximum compression | Long-term storage |

### Tuning Options

| Tune | Description |
|------|-------------|
| `film` | Optimized for film content |
| `animation` | Optimized for animated content |
| `lowlatency` | Minimize encoding delay |
| `ssim` | Optimize for SSIM metric |
| `psnr` | Optimize for PSNR metric |

### Rate Control Modes

```bash
# Constant Rate Factor (perceptual quality)
neuroflow -i input.mp4 -crf 23 output.mp4

# Constant Quantizer
neuroflow -i input.mp4 -cq 20 output.mp4

# Average Bitrate
neuroflow -i input.mp4 -b:v 5M output.mp4

# 2-Pass VBR
neuroflow -i input.mp4 -b:v 5M -pass 1 output.mp4
neuroflow -i input.mp4 -b:v 5M -pass 2 output.mp4
```

## API Reference

### Video Encoding

```rust
use neuroflow::codec::VideoEncoder;
use neuroflow::common::PixelFormat;

// Create encoder
let mut encoder = VideoEncoder::new_neuroflow();
encoder.set_preset("fast");
encoder.set_crf(23.0);
encoder.set_pixel_format(PixelFormat::YUV420P);

// Encode frame
let frame = load_frame();
let encoded = encoder.encode(&frame)?;
```

### Audio Encoding

```rust
use neuroflow::codec::AudioEncoder;

// Create POAL encoder (lossless)
let mut encoder = AudioEncoder::new_poal();
encoder.set_sample_rate(48000);
encoder.set_channels(2);

// Encode samples
let samples = load_audio();
let encoded = encoder.encode(&samples)?;
```

### Filter Graph

```rust
use neuroflow::filter::FilterGraph;

// Parse filter description
let graph = FilterGraph::parse("scale=w=1920:h=1080,crop=x=0:y=0:w=1920:h=800")?;

// Process frame
let output = graph.process_video(&input_frame)?;
```

### Container Muxing

```rust
use neuroflow::format::{Container, ContainerFormat};

// Create Matroska container
let mut container = Container::new(ContainerFormat::Matroska);
container.add_video_track(codec_params);
container.add_audio_track(codec_params);

// Write packets
container.write_packet(video_packet)?;
container.write_packet(audio_packet)?;
```

## Examples

### Transcoding Pipeline

```rust
use neuroflow::{VideoEncoder, FilterGraph, Container};

fn transcode(input: &str, output: &str) -> Result<()> {
    // Open input
    let mut input_container = Container::open(input)?;
    
    // Create filter graph
    let filters = FilterGraph::parse("scale=w=1920:h=1080")?;
    
    // Create encoder
    let mut encoder = VideoEncoder::new_neuroflow();
    encoder.set_crf(23.0);
    
    // Create output container
    let mut output_container = Container::create(output, ContainerFormat::Matroska)?;
    
    // Process frames
    while let Some(frame) = input_container.read_video_frame()? {
        let filtered = filters.process_video(&frame)?;
        let encoded = encoder.encode(&filtered)?;
        output_container.write_packet(encoded)?;
    }
    
    Ok(())
}
```

### Live Streaming

```rust
use neuroflow::streaming::{RTMPClient, LowLatencyConfig};

fn stream_to_rtmp(input: &str, rtmp_url: &str) -> Result<()> {
    // Configure low latency
    let config = LowLatencyConfig::default();
    
    // Create RTMP client
    let mut client = RTMPClient::new(rtmp_url, "stream_key");
    client.connect()?;
    
    // Encode and send frames
    while let Some(frame) = capture_frame() {
        let encoded = encode_low_latency(&frame, &config)?;
        client.publish(&encoded)?;
    }
    
    Ok(())
}
```

### ABR Ladder Generation

```rust
use neuroflow::streaming::{ABRManager, ABRLadder, EncoderSettings};

fn generate_abr(input: &str, output_dir: &str) -> Result<()> {
    // Standard HD ladder
    let ladder = ABRLadder::standard_hd();
    
    // Create manager
    let mut manager = ABRManager::new(ladder);
    manager.enable_hls(4.0, "stream");
    
    // Activate renditions
    for rendition in &manager.ladder.renditions {
        manager.activate_rendition(&rendition.name, EncoderSettings {
            crf: 23.0,
            preset: "fast".to_string(),
            max_bitrate: rendition.bitrate,
            buf_size: rendition.bitrate * 2,
        });
    }
    
    // Generate manifests
    let (hls_master, dash_mpd) = manager.generate_manifests()?;
    
    Ok(())
}
```

### Metadata Handling

```rust
use neuroflow::metadata::{StreamMetadata, HDRMetadata, SubtitleFormat};

fn add_metadata(file: &str) -> Result<()> {
    let mut metadata = StreamMetadata::new();
    
    // Basic metadata
    metadata.title = Some("My Video".to_string());
    metadata.artist = Some("Creator".to_string());
    
    // HDR10 metadata
    metadata.set_hdr10(1000, 1, 400, 200);
    
    // Add subtitle track
    let sub_track = metadata.add_subtitle(SubtitleFormat::WebVTT, "en");
    sub_track.add_event(0.0, 2.5, "Hello, World!");
    
    Ok(())
}
```

---

For more information, visit the [GitHub repository](https://github.com/neuroflow/neuroflow).
