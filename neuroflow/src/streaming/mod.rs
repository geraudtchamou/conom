//! Streaming protocols and packaging (RTMP, SRT, HLS, DASH)

use crate::common::{Error, Result};
use std::io::{Read, Write};

/// Streaming protocol types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamProtocol {
    RTMP,
    RTMPS,
    SRT,
    WebRTC,
    HTTP,
    HTTPS,
    UDP,
    TCP,
}

/// ABR ladder configuration for adaptive streaming
#[derive(Debug, Clone)]
pub struct ABRLadder {
    pub renditions: Vec<Rendition>,
}

#[derive(Debug, Clone)]
pub struct Rendition {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub bitrate: u64,
    pub frame_rate: f64,
    pub codec: String,
}

impl ABRLadder {
    /// Create a standard ABR ladder for common use cases
    pub fn standard() -> Self {
        ABRLadder {
            renditions: vec![
                Rendition {
                    name: "240p".to_string(),
                    width: 426,
                    height: 240,
                    bitrate: 400_000,
                    frame_rate: 30.0,
                    codec: "h264".to_string(),
                },
                Rendition {
                    name: "360p".to_string(),
                    width: 640,
                    height: 360,
                    bitrate: 800_000,
                    frame_rate: 30.0,
                    codec: "h264".to_string(),
                },
                Rendition {
                    name: "480p".to_string(),
                    width: 854,
                    height: 480,
                    bitrate: 1_400_000,
                    frame_rate: 30.0,
                    codec: "h264".to_string(),
                },
                Rendition {
                    name: "720p".to_string(),
                    width: 1280,
                    height: 720,
                    bitrate: 2_800_000,
                    frame_rate: 30.0,
                    codec: "h264".to_string(),
                },
                Rendition {
                    name: "1080p".to_string(),
                    width: 1920,
                    height: 1080,
                    bitrate: 5_000_000,
                    frame_rate: 30.0,
                    codec: "h264".to_string(),
                },
            ],
        }
    }
    
    /// Create a high-quality ABR ladder
    pub fn high_quality() -> Self {
        ABRLadder {
            renditions: vec![
                Rendition {
                    name: "720p".to_string(),
                    width: 1280,
                    height: 720,
                    bitrate: 4_500_000,
                    frame_rate: 60.0,
                    codec: "av1".to_string(),
                },
                Rendition {
                    name: "1080p".to_string(),
                    width: 1920,
                    height: 1080,
                    bitrate: 8_000_000,
                    frame_rate: 60.0,
                    codec: "av1".to_string(),
                },
                Rendition {
                    name: "1440p".to_string(),
                    width: 2560,
                    height: 1440,
                    bitrate: 16_000_000,
                    frame_rate: 60.0,
                    codec: "av1".to_string(),
                },
                Rendition {
                    name: "2160p".to_string(),
                    width: 3840,
                    height: 2160,
                    bitrate: 35_000_000,
                    frame_rate: 60.0,
                    codec: "av1".to_string(),
                },
            ],
        }
    }
}

/// HLS packager for HTTP Live Streaming
pub struct HLSPackager<W: Write> {
    output_dir: String,
    segment_duration: f64,
    playlist_type: PlaylistType,
    segments: Vec<SegmentInfo>,
    writer: Option<W>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaylistType {
    VOD,      // Video on Demand
    EVENT,    // Event (growing playlist)
    LIVE,     // Live (sliding window)
}

#[derive(Debug, Clone)]
pub struct SegmentInfo {
    pub duration: f64,
    pub title: String,
    pub uri: String,
    pub byte_range: Option<(u64, u64)>,
}

impl<W: Write> HLSPackager<W> {
    pub fn new(output_dir: &str, segment_duration: f64) -> Self {
        HLSPackager {
            output_dir: output_dir.to_string(),
            segment_duration,
            playlist_type: PlaylistType::VOD,
            segments: Vec::new(),
            writer: None,
        }
    }
    
    /// Set playlist type
    pub fn set_playlist_type(&mut self, playlist_type: PlaylistType) {
        self.playlist_type = playlist_type;
    }
    
    /// Generate master playlist for ABR
    pub fn generate_master_playlist(&self, abrladder: &ABRLadder) -> String {
        let mut m3u8 = String::from("#EXTM3U\n");
        
        for rendition in &abrladder.renditions {
            m3u8.push_str(&format!(
                "#EXT-X-STREAM-INF:BANDWIDTH={},RESOLUTION={}x{},FRAME-RATE={:.2}\n",
                rendition.bitrate,
                rendition.width,
                rendition.height,
                rendition.frame_rate
            ));
            m3u8.push_str(&format!("{}_playlist.m3u8\n", rendition.name));
        }
        
        m3u8
    }
    
    /// Generate media playlist
    pub fn generate_media_playlist(&self) -> String {
        let mut m3u8 = String::from("#EXTM3U\n");
        m3u8.push_str("#EXT-X-VERSION:3\n");
        
        match self.playlist_type {
            PlaylistType::VOD => {
                m3u8.push_str("#EXT-X-PLAYLIST-TYPE:VOD\n");
            },
            PlaylistType::EVENT => {
                m3u8.push_str("#EXT-X-PLAYLIST-TYPE:EVENT\n");
            },
            PlaylistType::LIVE => {
                // For live, add target duration and media sequence
                m3u8.push_str(&format!("#EXT-X-TARGETDURATION:{}\n", 
                    self.segments.iter()
                        .map(|s| s.duration.ceil() as u64)
                        .max()
                        .unwrap_or(6)
                ));
                m3u8.push_str("#EXT-X-MEDIA-SEQUENCE:0\n");
            },
        }
        
        m3u8.push_str("#EXT-X-INDEPENDENT-SEGMENTS\n");
        
        for segment in &self.segments {
            m3u8.push_str(&format!("#EXTINF:{:.3},{}\n", segment.duration, segment.title));
            if let Some((offset, size)) = segment.byte_range {
                m3u8.push_str(&format!("#EXT-X-BYTERANGE:{}@\n{}\n", size, offset));
            }
            m3u8.push_str(&segment.uri);
            m3u8.push('\n');
        }
        
        if self.playlist_type == PlaylistType::VOD {
            m3u8.push_str("#EXT-X-ENDLIST\n");
        }
        
        m3u8
    }
    
    /// Add a segment to the playlist
    pub fn add_segment(&mut self, duration: f64, title: &str, uri: &str) {
        self.segments.push(SegmentInfo {
            duration,
            title: title.to_string(),
            uri: uri.to_string(),
            byte_range: None,
        });
    }
}

/// DASH packager for MPEG-DASH streaming
pub struct DASHPackager {
    segment_duration: f64,
    mpd_type: MPDType,
    min_buffer_time: f64,
    time_shift_buffer_depth: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MPDType {
    Static,  // VOD
    Dynamic, // Live
}

impl DASHPackager {
    pub fn new(segment_duration: f64) -> Self {
        DASHPackager {
            segment_duration,
            mpd_type: MPDType::Static,
            min_buffer_time: 1.5,
            time_shift_buffer_depth: 60.0,
        }
    }
    
    /// Generate MPD manifest
    pub fn generate_mpd(&self, abrladder: &ABRLadder, total_duration: f64) -> String {
        let mut mpd = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<MPD xmlns="urn:mpeg:dash:schema:mpd:2011"
     type="{mpd_type}"
     profiles="urn:mpeg:dash:profile:isoff-main:2011"
     minBufferTime="PT{min_buffer_time}S"
     timeShiftBufferDepth="PT{tsbd}S"
     availabilityStartTime="1970-01-01T00:00:00Z"
     publishTime="1970-01-01T00:00:00Z"
     minimumUpdatePeriod="PT{update_period}S">
  <Period id="0" start="PT0S">
"#,
            mpd_type = match self.mpd_type {
                MPDType::Static => "static",
                MPDType::Dynamic => "dynamic",
            },
            min_buffer_time = self.min_buffer_time,
            tsbd = self.time_shift_buffer_depth,
            update_period = if self.mpd_type == MPDType::Dynamic { 5.0 } else { 0.0 },
        );
        
        // Video adaptation set
        mpd.push_str("    <AdaptationSet mimeType=\"video/mp4\" startWithSAP=\"1\" segmentAlignment=\"true\">\n");
        
        for (idx, rendition) in abrladder.renditions.iter().enumerate() {
            mpd.push_str(&format!(
                r#"      <Representation id="{}" codecs="{}" width="{}" height="{}" frameRate="{:.2}" bandwidth="{}">
        <BaseURL>video_{}.m4s</BaseURL>
        <SegmentTemplate timescale="90000" duration="{}" initialization="video_init.mp4" media="video_$Number$.m4s"/>
      </Representation>
"#,
                idx,
                rendition.codec,
                rendition.width,
                rendition.height,
                rendition.frame_rate,
                rendition.bitrate,
                idx,
                (self.segment_duration * 90000.0) as u64,
            ));
        }
        
        mpd.push_str("    </AdaptationSet>\n");
        
        // Audio adaptation set (simplified)
        mpd.push_str(r#"    <AdaptationSet mimeType="audio/mp4" startWithSAP="1" segmentAlignment="true">
      <Representation id="a0" codecs="mp4a.40.2" audioSamplingRate="48000" bandwidth="128000">
        <BaseURL>audio.m4s</BaseURL>
        <SegmentTemplate timescale="90000" duration="5400000" initialization="audio_init.mp4" media="audio_$Number$.m4s"/>
      </Representation>
    </AdaptationSet>
"#);
        
        mpd.push_str("  </Period>\n</MPD>\n");
        
        mpd
    }
}

/// RTMP client for live streaming
pub struct RTMPClient {
    url: String,
    stream_key: String,
    connected: bool,
}

impl RTMPClient {
    pub fn new(url: &str, stream_key: &str) -> Self {
        RTMPClient {
            url: url.to_string(),
            stream_key: stream_key.to_string(),
            connected: false,
        }
    }
    
    /// Connect to RTMP server
    pub fn connect(&mut self) -> Result<()> {
        // Simplified - would implement full RTMP handshake
        self.connected = true;
        Ok(())
    }
    
    /// Send video/audio data
    pub fn send(&mut self, _data: &[u8], _is_video: bool) -> Result<()> {
        if !self.connected {
            return Err(Error::Streaming("Not connected".into()));
        }
        // Would implement RTMP chunk sending
        Ok(())
    }
    
    /// Disconnect from server
    pub fn disconnect(&mut self) -> Result<()> {
        self.connected = false;
        Ok(())
    }
}

/// SRT (Secure Reliable Transport) client
pub struct SRTClient {
    host: String,
    port: u16,
    stream_id: String,
    latency_ms: u32,
}

impl SRTClient {
    pub fn new(host: &str, port: u16, stream_id: &str) -> Self {
        SRTClient {
            host: host.to_string(),
            port,
            stream_id: stream_id.to_string(),
            latency_ms: 120, // Default 120ms latency
        }
    }
    
    /// Set latency
    pub fn set_latency(&mut self, latency_ms: u32) {
        self.latency_ms = latency_ms;
    }
    
    /// Connect to SRT endpoint
    pub fn connect(&self) -> Result<SRTConnection> {
        // Would implement full SRT connection
        Ok(SRTConnection {})
    }
}

pub struct SRTConnection {}

impl Write for SRTConnection {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        // Would send via SRT
        Ok(buf.len())
    }
    
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Error resilience tools
pub struct ErrorResilience {
    fec_enabled: bool,
    slice_partitions: usize,
    redundant_slices: usize,
}

impl ErrorResilience {
    pub fn new() -> Self {
        ErrorResilience {
            fec_enabled: false,
            slice_partitions: 1,
            redundant_slices: 0,
        }
    }
    
    /// Enable Forward Error Correction
    pub fn with_fec(mut self, enabled: bool) -> Self {
        self.fec_enabled = enabled;
        self
    }
    
    /// Set number of slice partitions for error resilience
    pub fn with_slice_partitions(mut self, partitions: usize) -> Self {
        self.slice_partitions = partitions;
        self
    }
    
    /// Add redundant slices for recovery
    pub fn with_redundant_slices(mut self, count: usize) -> Self {
        self.redundant_slices = count;
        self
    }
    
    /// Generate FEC data
    pub fn generate_fec(&self, data: &[u8]) -> Vec<u8> {
        if !self.fec_enabled {
            return Vec::new();
        }
        
        // Simple XOR-based FEC (production would use Reed-Solomon)
        let mut fec = vec![0u8; data.len() / self.slice_partitions.max(1)];
        for (i, &byte) in data.iter().enumerate() {
            fec[i % fec.len()] ^= byte;
        }
        fec
    }
}

impl Default for ErrorResilience {
    fn default() -> Self {
        Self::new()
    }
}

/// Multiple Description Coding for error resilience
pub struct MultipleDescriptionCoding {
    descriptions: usize,
}

impl MultipleDescriptionCoding {
    pub fn new(descriptions: usize) -> Self {
        MultipleDescriptionCoding { descriptions }
    }
    
    /// Encode into multiple descriptions
    pub fn encode(&self, data: &[u8]) -> Vec<Vec<u8>> {
        let mut result = Vec::with_capacity(self.descriptions);
        
        for i in 0..self.descriptions {
            let mut desc = Vec::new();
            for (idx, &byte) in data.iter().enumerate() {
                if idx % self.descriptions == i {
                    desc.push(byte);
                }
            }
            result.push(desc);
        }
        
        result
    }
    
    /// Decode from received descriptions
    pub fn decode(&self, descriptions: &[Vec<u8>]) -> Vec<u8> {
        if descriptions.is_empty() {
            return Vec::new();
        }
        
        let max_len = descriptions.iter().map(|d| d.len()).max().unwrap_or(0);
        let mut result = Vec::with_capacity(max_len * descriptions.len());
        
        for i in 0..max_len {
            for desc in descriptions {
                if i < desc.len() {
                    result.push(desc[i]);
                }
            }
        }
        
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_abr_ladder() {
        let ladder = ABRLadder::standard();
        assert_eq!(ladder.renditions.len(), 5);
        assert_eq!(ladder.renditions[0].name, "240p");
    }
    
    #[test]
    fn test_hls_playlist_generation() {
        let mut packager = HLSPackager::<Vec<u8>>::new("/tmp/hls", 4.0);
        packager.add_segment(4.0, "Segment 1", "segment_0.ts");
        packager.add_segment(4.0, "Segment 2", "segment_1.ts");
        
        let playlist = packager.generate_media_playlist();
        assert!(playlist.contains("#EXTM3U"));
        assert!(playlist.contains("segment_0.ts"));
    }
    
    #[test]
    fn test_dash_mpd_generation() {
        let packager = DASHPackager::new(4.0);
        let ladder = ABRLadder::standard();
        
        let mpd = packager.generate_mpd(&ladder, 60.0);
        assert!(mpd.contains("<MPD"));
        assert!(mpd.contains("AdaptationSet"));
    }
    
    #[test]
    fn test_mdc_encoding() {
        let mdc = MultipleDescriptionCoding::new(3);
        let data = vec![1, 2, 3, 4, 5, 6, 7, 8, 9];
        
        let descriptions = mdc.encode(&data);
        assert_eq!(descriptions.len(), 3);
        
        let decoded = mdc.decode(&descriptions);
        assert_eq!(decoded, data);
    }
}
