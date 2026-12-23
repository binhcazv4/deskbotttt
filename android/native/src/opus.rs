//! libopus (turned into Rust), as little of it as is needed.
use unsafe_libopus as o;

pub struct Encoder(*mut o::OpusEncoder);
unsafe impl Send for Encoder {}
impl Encoder {
    pub fn new() -> Result<Encoder, String> {
        Self::at(16000)
    }
    pub fn at(rate: i32) -> Result<Encoder, String> {
        let mut err = 0;
        // 2048: for speech
        let e = unsafe { o::opus_encoder_create(rate, 1, 2048, &mut err) };
        if e.is_null() || err != 0 {
            return Err(format!("opus: {err}"));
        }
        // half the work, no difference for a voice
        unsafe { o::opus_encoder_ctl!(e, o::OPUS_SET_COMPLEXITY_REQUEST, 5) };
        Ok(Encoder(e))
    }
    /// one frame
    pub fn encode(&mut self, pcm: &[i16]) -> Result<Vec<u8>, String> {
        let mut out = vec![0u8; 1500];
        let n = unsafe { o::opus_encode(self.0, pcm.as_ptr(), pcm.len() as i32, out.as_mut_ptr(), out.len() as i32) };
        if n <= 0 {
            return Err(format!("opus encode: {n}"));
        }
        out.truncate(n as usize);
        Ok(out)
    }
}
impl Drop for Encoder {
    fn drop(&mut self) {
        unsafe { o::opus_encoder_destroy(self.0) };
    }
}

pub struct Decoder(*mut o::OpusDecoder);
unsafe impl Send for Decoder {}
impl Decoder {
    pub fn new(rate: u32) -> Result<Decoder, String> {
        let mut err = 0;
        let d = unsafe { o::opus_decoder_create(rate as i32, 1, &mut err) };
        if d.is_null() || err != 0 {
            return Err(format!("opus: {err}"));
        }
        Ok(Decoder(d))
    }
    /// how many samples came out
    pub fn decode(&mut self, data: &[u8], pcm: &mut [i16]) -> Result<usize, String> {
        let n = unsafe { o::opus_decode(self.0, data.as_ptr(), data.len() as i32, pcm.as_mut_ptr(), pcm.len() as i32, 0) };
        if n < 0 {
            return Err(format!("opus decode: {n}"));
        }
        Ok(n as usize)
    }
}
impl Drop for Decoder {
    fn drop(&mut self) {
        unsafe { o::opus_decoder_destroy(self.0) };
    }
}
