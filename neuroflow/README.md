# NeuroFlow

Production-grade multimedia compression framework unifying cutting-edge neural compression with FFmpeg-style versatility.

## Features

### Core Compression Technology

- **NeuroFlow Base Codec**: Lossy compression using Invertible Neural Transform (INT)
  - RealNVP-style normalizing flow on 2×2 pixel blocks / 4-sample audio vectors
  - Exactly invertible transform - quantization is the only distortion source
  - Pre-trained weights embedded in binary
  - Hierarchical coupling for larger transforms (4×4, 8×8)
  - Fast 64-bit range coder with learned Laplacian probability model
  - Motion compensation with dense block-based estimation
  - Scene change detection and adaptive keyframe insertion
  - Multi-reference frames (up to 8), B-frames, hierarchical coding

### Three Novel Lossless Codecs

1. **NLV (NeuroLossless Video)**
   - Integer-only invertible neural transform
   - Temporal decorrelation via dense optical flow
   - Context-adaptive arithmetic coding
   - Adaptive keyframe selection

2. **POAL (Predicted Optimized Audio Lossless)**
   - Forward adaptive linear prediction (LPC order 1-32)
   - Model selection via minimum description length
   - Reversible mid/side stereo decorrelation
   - Multichannel support (5.1/7.1)

3. **MMLV (Mixed Model Lossless Video)**
   - Block-adaptive spatial/frequency prediction
   - 35+ intra prediction modes
   - Reversible integer DCT
   - CABAC entropy coding
   - Reversible color transform (YCoCg-R)

### FFmpeg-Inspired Architecture

- Container mux/demux: Matroska, MP4, WebM, raw streams
- Multiple video/audio/subtitle track handling
- Pixel format conversion pipeline
- High-quality scaler (Lanczos, bicubic)
- Audio resampler and channel mixer
- Filter graph engine with chainable filters
- Rate control: CQP, CRF, ABR, 2-pass VBR
- Presets: ultrafast, fast, medium, slow, veryslow

### Streaming & Packaging

- HLS (fMP4) and MPEG-DASH packager
- RTMP, SRT, WebRTC support
- ABR ladder generation
- Error resilience: FEC, slice partitions, MDC

### Advanced Features

- Neural pre/post-processing filters
- Perceptual optimization (VMAF/LPIPS/SSIM)
- Region of Interest (ROI) encoding
- HDR metadata pass-through (HDR10, Dolby Vision)
- SIMD acceleration (SSE/AVX2/NEON)
- Optional GPU offload (Vulkan/CUDA)

## Installation

```bash
cargo install neuroflow
```

Or build from source:

```bash
git clone https://github.com/neuroflow/neuroflow.git
cd neuroflow
cargo build --release
```

## Usage

### Basic Encoding

```bash
# Lossless video encoding with NLV
neuroflow -i input.mkv -c:v nlv output.nlv

# Lossless audio encoding with POAL
neuroflow -i input.wav -c:a poal output.poal

# Mixed model lossless video
neuroflow -i input.yuv -c:v mmlv -preset fast output.mmlv

# Lossy encoding with CRF
neuroflow -i input.mp4 -c:v base --crf 23 output.mkv
```

### Filtering

```bash
# Scale and crop
neuroflow -i input.mp4 -vf "scale=1920:1080,crop=1280:720:100:100" output.mkv

# Complex filter graph
neuroflow -i input.mp4 -filter_complex "[0:v]scale=640:480[bg];[0:v]crop=320:240[fg];[bg][fg]overlay=10:10" output.mkv
```

### Streaming

```bash
# Package for HLS
neuroflow package -i input.mp4 -o ./hls_output --format hls

# Start streaming server
neuroflow server --port 8080 --protocol rtmp
```

### Probing

```bash
# Show stream information
neuroflow probe input.mp4 --show_streams

# JSON output
neuroflow probe input.mp4 --show_streams --json
```

### Comparison

```bash
# Compare quality metrics
neuroflow compare --ref original.mp4 --dist encoded.mp4 --metrics psnr,ssim,vmaf
```

## API Usage

```rust
use neuroflow::codec::{VideoEncoder, VideoEncoderTrait};
use neuroflow::common::{Frame, PixelFormat};

// Create NLV encoder
let mut encoder = VideoEncoder::new_neurolossless();
encoder.set_preset("fast");

// Encode a frame
let frame = Frame::new(1920, 1080, PixelFormat::YUV420P);
let encoded = encoder.encode(&frame)?;

println!("Encoded {} bytes", encoded.len());
```

## Architecture

```
neuroflow/
├── core/            # INT, entropy coder, quantization
├── codec/           # Video/audio encoders & decoders
│   ├── nlv.rs       # NeuroLossless Video
│   ├── mmlv.rs      # Mixed Model Lossless Video  
│   └── poal.rs      # Predicted Optimized Audio Lossless
├── format/          # Container mux/demux
├── filter/          # Filter graph engine
├── resample/        # Scaling, resampling, format conversion
├── streaming/       # HLS/DASH packaging, RTMP/SRT
├── cli/             # Command-line interface
└── common/          # Shared types, traits, utilities
```

## Benchmarks

| Codec | Mode | Speed | Compression Ratio |
|-------|------|-------|-------------------|
| NLV   | Lossless | ~50 fps @ 1080p | 2.5:1 (varies) |
| MMLV  | Lossless | ~30 fps @ 1080p | 3.0:1 (varies) |
| POAL  | Lossless | ~100x realtime | 2.0:1 (varies) |
| Base  | CRF 23 | ~60 fps @ 1080p | 50:1 (varies) |

*Results vary based on content and preset*

## License

Licensed under either of:
- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT License ([LICENSE-MIT](LICENSE-MIT))

at your option.

## Contributing

Contributions welcome! Please see [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines.
