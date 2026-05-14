//! Container formats: muxing/demuxing for Matroska, MP4, WebM, and raw streams

use crate::common::{Error, Frame, AudioFrame, Result};
use std::io::{Read, Write, Seek};

/// Container format types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerType {
    Matroska,
    MP4,
    WebM,
    RawVideo,
    RawAudio,
    NeuroFlow,
}

/// Stream information
#[derive(Debug, Clone)]
pub struct StreamInfo {
    pub index: usize,
    pub stream_type: StreamType,
    pub codec_id: String,
    pub time_base: (u32, u32), // numerator, denominator
    pub duration: i64,
    pub language: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamType {
    Video,
    Audio,
    Subtitle,
    Data,
    Attachment,
}

/// Packet structure for muxing/demuxing
#[derive(Debug, Clone)]
pub struct Packet {
    pub stream_index: usize,
    pub pts: i64,
    pub dts: i64,
    pub duration: i64,
    pub is_keyframe: bool,
    pub data: Vec<u8>,
}

impl Packet {
    pub fn new(stream_index: usize, data: Vec<u8>) -> Self {
        Packet {
            stream_index,
            pts: 0,
            dts: 0,
            duration: 0,
            is_keyframe: false,
            data,
        }
    }
}

/// Demuxer trait
pub trait DemuxerTrait {
    fn read_packet(&mut self) -> Result<Option<Packet>>;
    fn get_streams(&self) -> &[StreamInfo];
    fn seek(&mut self, timestamp: i64) -> Result<()>;
}

/// Muxer trait
pub trait MuxerTrait {
    fn write_header(&mut self) -> Result<()>;
    fn write_packet(&mut self, packet: &Packet) -> Result<()>;
    fn write_trailer(&mut self) -> Result<()>;
    fn add_stream(&mut self, info: StreamInfo) -> Result<usize>;
}

/// Matroska demuxer
pub struct MatroskaDemuxer<R: Read + Seek> {
    input: R,
    streams: Vec<StreamInfo>,
    current_segment_pos: u64,
    segment_duration: i64,
}

impl<R: Read + Seek> MatroskaDemuxer<R> {
    pub fn new(mut input: R) -> Result<Self> {
        // Parse EBML header and Matroska segments
        // Simplified implementation
        Ok(MatroskaDemuxer {
            input,
            streams: Vec::new(),
            current_segment_pos: 0,
            segment_duration: 0,
        })
    }
}

impl<R: Read + Seek> DemuxerTrait for MatroskaDemuxer<R> {
    fn read_packet(&mut self) -> Result<Option<Packet>> {
        // Read EBML element and extract packet data
        Ok(None) // Placeholder
    }
    
    fn get_streams(&self) -> &[StreamInfo] {
        &self.streams
    }
    
    fn seek(&mut self, _timestamp: i64) -> Result<()> {
        Ok(())
    }
}

/// Matroska muxer
pub struct MatroskaMuxer<W: Write + Seek> {
    output: W,
    streams: Vec<StreamInfo>,
    written_header: bool,
}

impl<W: Write + Seek> MatroskaMuxer<W> {
    pub fn new(output: W) -> Self {
        MatroskaMuxer {
            output,
            streams: Vec::new(),
            written_header: false,
        }
    }
}

impl<W: Write + Seek> MuxerTrait for MatroskaMuxer<W> {
    fn write_header(&mut self) -> Result<()> {
        // Write EBML header
        self.output.write_all(&[0x1A, 0x45, 0xDF, 0xA3])?; // EBML magic number
        
        // Write EBML version
        self.output.write_all(&[0x42, 0x86, 0x81, 0x01])?; // EBMLVersion = 1
        
        self.written_header = true;
        Ok(())
    }
    
    fn write_packet(&mut self, _packet: &Packet) -> Result<()> {
        if !self.written_header {
            self.write_header()?;
        }
        // Write SimpleBlock or BlockGroup
        Ok(())
    }
    
    fn write_trailer(&mut self) -> Result<()> {
        // Finalize file
        Ok(())
    }
    
    fn add_stream(&mut self, info: StreamInfo) -> Result<usize> {
        let index = self.streams.len();
        self.streams.push(info);
        Ok(index)
    }
}

/// MP4 demuxer
pub struct MP4Demuxer<R: Read + Seek> {
    input: R,
    streams: Vec<StreamInfo>,
}

impl<R: Read + Seek> MP4Demuxer<R> {
    pub fn new(mut input: R) -> Result<Self> {
        // Parse ftyp, moov boxes
        Ok(MP4Demuxer {
            input,
            streams: Vec::new(),
        })
    }
}

impl<R: Read + Seek> DemuxerTrait for MP4Demuxer<R> {
    fn read_packet(&mut self) -> Result<Option<Packet>> {
        Ok(None)
    }
    
    fn get_streams(&self) -> &[StreamInfo] {
        &self.streams
    }
    
    fn seek(&mut self, _timestamp: i64) -> Result<()> {
        Ok(())
    }
}

/// MP4 muxer (fragmented MP4 for streaming)
pub struct MP4Muxer<W: Write + Seek> {
    output: W,
    streams: Vec<StreamInfo>,
    fragment_duration: u32,
}

impl<W: Write + Seek> MP4Muxer<W> {
    pub fn new(output: W) -> Self {
        MP4Muxer {
            output,
            streams: Vec::new(),
            fragment_duration: 1000, // 1 second fragments
        }
    }
    
    /// Enable fragmented MP4 output for HLS/DASH
    pub fn set_fragmented(&mut self, fragment_duration_ms: u32) {
        self.fragment_duration = fragment_duration_ms;
    }
}

impl<W: Write + Seek> MuxerTrait for MP4Muxer<W> {
    fn write_header(&mut self) -> Result<()> {
        // Write ftyp box
        self.output.write_all(&[
            0x00, 0x00, 0x00, 0x1C, // size
            b'f', b't', b'y', b'p', // type
            b'i', b's', b'o', b'm', // major brand
            0x00, 0x00, 0x00, 0x01, // minor version
            b'i', b's', b'o', b'm', // compatible brand
            b'a', b'v', b'c', b'1', // compatible brand
        ])?;
        Ok(())
    }
    
    fn write_packet(&mut self, _packet: &Packet) -> Result<()> {
        Ok(())
    }
    
    fn write_trailer(&mut self) -> Result<()> {
        Ok(())
    }
    
    fn add_stream(&mut self, info: StreamInfo) -> Result<usize> {
        let index = self.streams.len();
        self.streams.push(info);
        Ok(index)
    }
}

/// Raw video demuxer
pub struct RawVideoDemuxer<R: Read> {
    input: R,
    width: u32,
    height: u32,
    format: crate::common::PixelFormat,
    frame_size: usize,
}

impl<R: Read> RawVideoDemuxer<R> {
    pub fn new(input: R, width: u32, height: u32, format: crate::common::PixelFormat) -> Self {
        let bytes_per_pixel = format.bytes_per_pixel();
        let frame_size = (width * height * bytes_per_pixel as u32) as usize;
        
        RawVideoDemuxer {
            input,
            width,
            height,
            format,
            frame_size,
        }
    }
}

impl<R: Read> DemuxerTrait for RawVideoDemuxer<R> {
    fn read_packet(&mut self) -> Result<Option<Packet>> {
        let mut data = vec![0u8; self.frame_size];
        let bytes_read = self.input.read(&mut data)?;
        
        if bytes_read == 0 {
            return Ok(None);
        }
        
        if bytes_read < self.frame_size {
            data.truncate(bytes_read);
        }
        
        Ok(Some(Packet::new(0, data)))
    }
    
    fn get_streams(&self) -> &[StreamInfo] {
        // Would need to store stream info
        &[]
    }
    
    fn seek(&mut self, _timestamp: i64) -> Result<()> {
        Err(Error::NotImplemented("Seek not supported for raw video".into()))
    }
}

/// WebM muxer (subset of Matroska for VP9/AV1 + Opus/Vorbis)
pub struct WebMMuxer<W: Write + Seek> {
    inner: MatroskaMuxer<W>,
}

impl<W: Write + Seek> WebMMuxer<W> {
    pub fn new(output: W) -> Self {
        WebMMuxer {
            inner: MatroskaMuxer::new(output),
        }
    }
}

impl<W: Write + Seek> MuxerTrait for WebMMuxer<W> {
    fn write_header(&mut self) -> Result<()> {
        self.inner.write_header()
    }
    
    fn write_packet(&mut self, packet: &Packet) -> Result<()> {
        self.inner.write_packet(packet)
    }
    
    fn write_trailer(&mut self) -> Result<()> {
        self.inner.write_trailer()
    }
    
    fn add_stream(&mut self, info: StreamInfo) -> Result<usize> {
        self.inner.add_stream(info)
    }
}

/// Key frame index for fast seeking
#[derive(Debug, Clone)]
pub struct KeyFrameIndex {
    entries: Vec<KeyFrameEntry>,
}

#[derive(Debug, Clone)]
pub struct KeyFrameEntry {
    pub timestamp: i64,
    pub byte_offset: u64,
    pub stream_index: usize,
}

impl KeyFrameIndex {
    pub fn new() -> Self {
        KeyFrameIndex {
            entries: Vec::new(),
        }
    }
    
    pub fn add(&mut self, timestamp: i64, byte_offset: u64, stream_index: usize) {
        self.entries.push(KeyFrameEntry {
            timestamp,
            byte_offset,
            stream_index,
        });
    }
    
    /// Find nearest key frame at or before timestamp
    pub fn find_nearest(&self, timestamp: i64) -> Option<&KeyFrameEntry> {
        self.entries
            .iter()
            .filter(|e| e.timestamp <= timestamp)
            .last()
    }
    
    /// Get all key frames for a stream
    pub fn get_for_stream(&self, stream_index: usize) -> Vec<&KeyFrameEntry> {
        self.entries
            .iter()
            .filter(|e| e.stream_index == stream_index)
            .collect()
    }
}

impl Default for KeyFrameIndex {
    fn default() -> Self {
        Self::new()
    }
}

/// Edit list support for precise trimming
#[derive(Debug, Clone)]
pub struct EditList {
    pub entries: Vec<EditListEntry>,
}

#[derive(Debug, Clone)]
pub struct EditListEntry {
    pub segment_duration: i64,
    pub media_time: i64,
    pub media_rate: i32,
}

impl EditList {
    pub fn new() -> Self {
        EditList {
            entries: Vec::new(),
        }
    }
    
    /// Add an edit entry for trimming
    pub fn add_trim(&mut self, start: i64, duration: i64) {
        self.entries.push(EditListEntry {
            segment_duration: duration,
            media_time: start,
            media_rate: 1,
        });
    }
}

impl Default for EditList {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_key_frame_index() {
        let mut index = KeyFrameIndex::new();
        index.add(0, 0, 0);
        index.add(1000, 1024, 0);
        index.add(2000, 2048, 0);
        
        let nearest = index.find_nearest(1500);
        assert!(nearest.is_some());
        assert_eq!(nearest.unwrap().timestamp, 1000);
    }
    
    #[test]
    fn test_edit_list() {
        let mut edit = EditList::new();
        edit.add_trim(500, 2000);
        
        assert_eq!(edit.entries.len(), 1);
        assert_eq!(edit.entries[0].media_time, 500);
        assert_eq!(edit.entries[0].segment_duration, 2000);
    }
}
