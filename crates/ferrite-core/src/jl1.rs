//! JungleLink JL1, copyright (c) 2026 DX Jungle.
//! SPDX-License-Identifier: GPL-3.0-or-later
//! FM-only radio port of DX Jungle's junglelink-{protocol,modem}.mjs.
//! Wire format unchanged; no session or relay. Directed CHAT to this station
//! is ACKed (the one automatic transmission, as in the web session).

pub const MAX_PACKET: usize = 512;
pub const MAX_TEXT: usize = 64;
/// Display text kept for one received frame: a whole web fragment (180 bytes)
/// plus its "SRC > DST: " heading fits, and four 64-byte event-log records
/// (DEC-4.5 part records) hold it exactly. Longer is cut with a trailing
/// "...", never silently.
pub const MAX_RX_TEXT: usize = 256;
/// Frame types this tool shows (web JL_TYPES).
pub const KIND_HELLO: u8 = 1;
pub const KIND_CHAT: u8 = 4;
pub const KIND_CQ: u8 = 5;
pub const KIND_ACK: u8 = 6;
pub const MAX_TX: usize = 18 + 10 + 1 + MAX_TEXT;
pub const SYM: usize = 320;
const N: usize = 256;
const CP: usize = 64;
const MAX_CODE: usize = 8400;
// Each soft metric is -30..30: six signed bits preserve the full precision.
// Four metrics occupy three bytes; one guard byte permits the last read.
const LLR_BYTES: usize = (MAX_CODE * 6 + 7) / 8 + 1;
const TX_CODE_BYTES: usize = (MAX_TX * 16 + 152 + 7) / 8;
const TRACE: usize = 48;
const FIRST: usize = 11;
const CARRIERS: usize = 43;
const DATA: usize = 35;
const GUARD: usize = 360;
const SCALE: f32 = 0.70710678;
const QAM: f32 = 0.31622777;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packet<const CAP: usize = MAX_PACKET> {
    pub len: u16,
    pub bytes: [u8; CAP],
}
impl<const CAP: usize> Packet<CAP> {
    pub const fn empty() -> Self { Self { len: 0, bytes: [0; CAP] } }
    pub fn data(&self) -> &[u8] { &self.bytes[..(self.len as usize).min(CAP)] }
}
/// Short broadcast TX must not carry a 512-byte RX buffer through the UI,
/// signal, and interrupt future.
pub type TxPacket = Packet<MAX_TX>;
/// One received frame, decoded for display: who sent it, who it was for, and
/// the text as the event log shows it (directed CHAT carries its
/// "SRC > DST: " heading, so a message for another station reads as such).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Message {
    pub name: [u8; 32],
    pub dst: [u8; 32],
    pub text: [u8; MAX_RX_TEXT],
    pub name_len: u8,
    pub dst_len: u8,
    pub text_len: u16,
    pub kind: u8,
    pub flags: u8,
    pub session: u16,
    pub msg_id: u16,
    pub frag_idx: u8,
    pub frag_count: u8,
    /// KIND_ACK only: the message and fragments it acknowledges.
    pub ack_msg_id: u16,
    pub ack_bitmap: u32,
}
impl Message {
    pub fn name(&self) -> &[u8] { &self.name[..self.name_len as usize] }
    pub fn dst(&self) -> &[u8] { &self.dst[..self.dst_len as usize] }
    pub fn text(&self) -> &[u8] { &self.text[..self.text_len as usize] }
    /// Addressed to this station: dst is the callsign, or callsign@user.
    /// Broadcast ("*") and groups ("@...") are not.
    pub fn to_call(&self, call: &[u8]) -> bool { directed_to(self.dst(), call) }
}
/// Whether `dst` names the station `call` (itself, or call@user).
pub fn directed_to(dst: &[u8], call: &[u8]) -> bool {
    !call.is_empty() && (dst == call || (dst.len() > call.len() && &dst[..call.len()] == call && dst[call.len()] == b'@'))
}
fn crc32(b: &[u8]) -> u32 {
    let mut c = !0u32;
    for &x in b {
        c ^= x as u32;
        for _ in 0..8 { c = (c >> 1) ^ if c & 1 != 0 { 0xedb88320 } else { 0 }; }
    }
    !c
}
fn crc16(b: &[u8]) -> u16 {
    let mut c = 0xffffu16;
    for &x in b {
        c ^= (x as u16) << 8;
        for _ in 0..8 { c = (c << 1) ^ if c & 0x8000 != 0 { 0x1021 } else { 0 }; }
    }
    c
}
// Named static: interrupt-path data stays in Ferrite's zero-wait flash.
// Do not let LLVM generate anonymous character-class tables in .slow_rodata.
static IDENTITY_ASCII: [u8; 256] = {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        let alnum = (i >= b'A' as usize && i <= b'Z' as usize)
            || (i >= b'0' as usize && i <= b'9' as usize);
        t[i] = (if alnum || i == b'/' as usize { 1 } else { 0 })
            | (if alnum || i == b'_' as usize || i == b'.' as usize || i == b'-' as usize { 2 } else { 0 });
        i += 1;
    }
    t
};
fn call_ok(call: &[u8]) -> bool {
    (2..=10).contains(&call.len()) && call.iter().all(|&c| IDENTITY_ASCII[c as usize] & 1 != 0)
}
fn frame(src: &[u8], dst: &[u8], kind: u8, flags: u8, session: u16, id: u16, payload: &[u8]) -> Option<TxPacket> {
    let mut p = TxPacket::empty();
    let b = &mut p.bytes;
    let n = 11 + src.len() + 1 + dst.len() + 2 + payload.len();
    if n + 4 > b.len() { return None; }
    b[..11].copy_from_slice(&[0x4a, 0x4c, 0x10 | kind, flags,
        (session >> 8) as u8, session as u8, (id >> 8) as u8, id as u8, 0, 1, src.len() as u8]);
    let mut at = 11 + src.len();
    b[11..at].copy_from_slice(src);
    b[at] = dst.len() as u8; at += 1;
    b[at..at + dst.len()].copy_from_slice(dst); at += dst.len();
    b[at..at + 2].copy_from_slice(&(payload.len() as u16).to_be_bytes()); at += 2;
    b[at..at + payload.len()].copy_from_slice(payload); at += payload.len();
    debug_assert_eq!(at, n);
    let c = crc32(&b[..at]); b[at..at + 4].copy_from_slice(&c.to_be_bytes());
    p.len = (at + 4) as u16;
    Some(p)
}
/// CQ announcement or a single CHAT fragment to '*'. Broadcast is never
/// ACKed and never retried (web: BROADCAST flag, fire-and-forget).
pub fn broadcast(call: &[u8], text: &[u8], id: u16, cq: bool) -> Option<TxPacket> {
    if !call_ok(call) || text.is_empty() || text.len() > MAX_TEXT ||
        !text.iter().all(|&b| (32..127).contains(&b)) { return None; }
    frame(call, b"*", if cq { KIND_CQ } else { KIND_CHAT }, 2, 0, if cq { 0 } else { id }, text)
}
/// The ACK for a directed CHAT frame addressed to this station, in the web
/// format: type ACK, the frame's session, payload acked msgId u16 BE,
/// received-fragment bitmap u32 BE, SNR unknown (0x80), no speed suggestion
/// (255). None for broadcast, another station's traffic, or our own echo.
pub fn ack(call: &[u8], m: &Message, bitmap: u32) -> Option<TxPacket> {
    if !call_ok(call) || m.kind != KIND_CHAT || !m.to_call(call) || directed_to(m.name(), call) {
        return None;
    }
    let mut payload = [0u8; 8];
    payload[..2].copy_from_slice(&m.msg_id.to_be_bytes());
    payload[2..6].copy_from_slice(&bitmap.to_be_bytes());
    payload[6] = 0x80;
    payload[7] = 255;
    frame(call, m.name(), KIND_ACK, 0, m.session, 0, &payload)
}
fn identity(b: &[u8], source: bool) -> bool {
    if b.is_empty() || b.len() > 32 { return false; }
    if b == b"*" { return !source; }
    // Scan once, without RangeInclusive/iterator state or any anonymous
    // constants in the DSP interrupt's path.
    let mut call_len = 0u8;
    let mut user_len = 0u8;
    let mut suffix = false;
    for &x in b {
        if x == b'@' {
            if suffix { return false; }
            suffix = true;
        } else {
            // SAFETY: x is u8; every possible value is in this 256-byte table.
            let flags = unsafe { *IDENTITY_ASCII.get_unchecked(x as usize) };
            if suffix {
                if flags & 2 == 0 { return false; }
                user_len += 1;
            } else {
                if flags & 1 == 0 { return false; }
                call_len += 1;
            }
        }
    }
    let valid_call = (call_len >= 2 && call_len <= 16) || (!source && call_len == 0 && suffix);
    valid_call && (!suffix || (user_len >= 1 && user_len <= 20))
}
/// Validate CRC, length and identity before showing a frame. HELLO, CHAT, CQ
/// and ACK are exposed, whoever they are addressed to: directed traffic for
/// another station is shown with its heading, never filtered out. Fragments
/// are labelled "[Part i/n]" and shown as they arrive (no reassembly: a
/// fragment's whole text is kept, so nothing is lost to a missing part).
/// Display text is capped at MAX_RX_TEXT with an explicit trailing "...";
/// non-ASCII is substituted for the radio's font.
pub fn message<const CAP: usize>(p: &Packet<CAP>) -> Option<Message> {
    let b = p.data();
    if b.len() < 21 || b[..2] != [0x4a,0x4c] || b[2] >> 4 != 1 { return None; }
    let n = b.len()-4;
    if crc32(&b[..n]).to_be_bytes() != b[n..] { return None; }
    let kind = b[2]&15;
    if !matches!(kind,KIND_HELLO|KIND_CHAT|KIND_CQ|KIND_ACK) || b[9] == 0 || b[9] > 24 || b[8] >= b[9] { return None; }
    let s = 11 + b[10] as usize;
    if s >= n || !identity(&b[11..s],true) { return None; }
    let d = s+1+b[s] as usize;
    if d+2 > n || !identity(&b[s+1..d],false) { return None; }
    let l = u16::from_be_bytes([b[d],b[d+1]]) as usize;
    if d+2+l != n { return None; }
    let mut text = &b[d+2..n];
    let (src, dst) = (&b[11..s], &b[s+1..d]);
    let mut m = Message { name:[0;32], dst:[0;32], text:[0;MAX_RX_TEXT], name_len:0, dst_len:0,
        text_len:0, kind, flags:b[3], session:u16::from_be_bytes([b[4],b[5]]),
        msg_id:u16::from_be_bytes([b[6],b[7]]), frag_idx:b[8], frag_count:b[9],
        ack_msg_id:0, ack_bitmap:0 };
    m.name[..src.len()].copy_from_slice(src); m.name_len = src.len() as u8;
    m.dst[..dst.len()].copy_from_slice(dst); m.dst_len = dst.len() as u8;
    // The heading, built in place: "[Part i/n] " first, then by kind.
    let mut k = 0usize;
    let mut put = |m: &mut Message, bytes: &[u8]| {
        for &x in bytes {
            if k < MAX_RX_TEXT { m.text[k] = if (32..127).contains(&x) { x } else { b'?' }; }
            k += 1;
        }
    };
    if b[9] > 1 {
        // "[Part 12/24] " without formatting machinery in the DSP path.
        let mut head = *b"[Part 00/00] ";
        head[6] = b'0' + (b[8] + 1) / 10; head[7] = b'0' + (b[8] + 1) % 10;
        head[9] = b'0' + b[9] / 10; head[10] = b'0' + b[9] % 10;
        put(&mut m, &head);
    }
    match kind {
        KIND_HELLO => {
            if text.len() < 9 { return None; }
            text = &text[9..];
            put(&mut m, b"HELLO ");
            put(&mut m, text);
        }
        KIND_CQ => { put(&mut m, b"CQ "); put(&mut m, text); }
        KIND_ACK => {
            if text.len() < 8 { return None; }
            m.ack_msg_id = u16::from_be_bytes([text[0], text[1]]);
            m.ack_bitmap = u32::from_be_bytes([text[2], text[3], text[4], text[5]]);
            put(&mut m, b"ACK ");
            put(&mut m, src); put(&mut m, b" > "); put(&mut m, dst);
            put(&mut m, b" msg ");
            // The acked id in decimal, no formatting machinery.
            let mut id = m.ack_msg_id;
            let mut digits = [0u8; 5]; let mut nd = 0;
            loop { digits[nd] = b'0' + (id % 10) as u8; nd += 1; id /= 10; if id == 0 { break; } }
            digits[..nd].reverse();
            put(&mut m, &digits[..nd]);
        }
        _ => {
            if dst != b"*" {
                put(&mut m, src); put(&mut m, b" > "); put(&mut m, dst); put(&mut m, b": ");
            }
            put(&mut m, text);
        }
    }
    if k > MAX_RX_TEXT {
        m.text[MAX_RX_TEXT-3..].copy_from_slice(b"...");
        k = MAX_RX_TEXT;
    }
    m.text_len = k as u16;
    Some(m)
}
fn parity(x: u8) -> u8 { (x.count_ones() & 1) as u8 }
fn scramble(i: usize) -> u8 {
    let mut x=(i as u32+1).wrapping_mul(2654435761);
    x ^= x>>13; x=x.wrapping_mul(0x5bd1e995); x^=x>>15; (x&1) as u8
}
fn perm(i: usize, rows: usize) -> usize { (i%rows)*DATA+i/rows }
fn coded_len(n: usize) -> usize { 2*(n*8+6) }
fn bps(speed: u8) -> usize { DATA*(1usize << speed) }
fn symbols(n: usize,speed:u8) -> usize { coded_len(n).div_ceil(bps(speed)) }
fn pilot(s:usize,i:usize)->f32 { if (s*7+i*3)%2==0 {1.0} else {-1.0} }
fn preamble(i:usize,second:bool)->f32 {
    let mut x=(i as u32+1).wrapping_mul(if second {40503} else {2654435761});
    x ^= x>>11; if x&1==0 {1.0} else {-1.0}
}
fn header(n: usize, speed:u8)->[u8;5] {
    let mut h=[0x4a,(speed<<6)|((n>>6) as u8),(n as u8&63)<<2,0,0];
    let c=crc16(&h[..3]); h[3..].copy_from_slice(&c.to_be_bytes()); h
}
// The convolutional encoder emits actual bits; storing eight per byte
// cuts the interrupt future's footprint without changing the waveform.
fn encode(b:&[u8],out:&mut [u8]) {
    out.fill(0); let mut state=0u8;
    for i in 0..b.len()*8+6 {
        let bit=if i<b.len()*8 {(b[i/8]>>(7-i%8))&1} else {0};
        let reg=(bit<<6)|state;
        let j=2*i;
        out[j/8]|=parity(reg&0o133)<<(j%8);
        out[(j+1)/8]|=parity(reg&0o171)<<((j+1)%8);
        state=reg>>1;
    }
}
fn code_bit(code:&[u8],i:usize)->u8 { (code[i/8]>>(i%8))&1 }
fn llr_put(p:&mut [u8],i:usize,v:i8) {
    let bit=6*i;
    let j=bit/8;
    let sh=bit%8;
    let w=u16::from_le_bytes([p[j],p[j+1]]);
    let w=(w & !(0x3fu16<<sh)) | (((v as u8 as u16)&63)<<sh);
    let b=w.to_le_bytes(); p[j]=b[0]; p[j+1]=b[1];
}
fn llr_get(p:&[u8],i:usize)->i16 {
    let bit=6*i;
    let j=bit/8;
    let w=u16::from_le_bytes([p[j],p[j+1]]);
    let v=((w>>(bit%8))&63) as i16;
    if v>=32 {v-64}else{v}
}
#[derive(Clone,Copy,Default)]
struct C {r:f32,i:f32}
impl C {
    fn mul(self,b:C)->C { C{r:self.r*b.r-self.i*b.i,i:self.r*b.i+self.i*b.r} }
    fn conj(self)->C {C{r:self.r,i:-self.i}}
    fn pow(self)->f32 {self.r*self.r+self.i*self.i}
    fn scale(self,s:f32)->C {C{r:self.r*s,i:self.i*s}}
}
fn fft(a:&mut [C;N],inv:bool) {
    for i in 0..N {
        let j=(i as u8).reverse_bits() as usize;
        if i<j {a.swap(i,j);}
    }
    let mut len=2;
    while len<=N {
        for base in (0..N).step_by(len) {
            for j in 0..len/2 {
                let k=j*N/len;
                let w=C{r:COS[k],i:if inv {SIN[k]} else {-SIN[k]}};
                let x=a[base+j]; let y=a[base+j+len/2].mul(w);
                a[base+j]=C{r:x.r+y.r,i:x.i+y.i};
                a[base+j+len/2]=C{r:x.r-y.r,i:x.i-y.i};
            }
        }
        len*=2;
    }
}
fn map(bits:&[u8], speed:u8)->C {
    let sign=|b:u8| if b!=0 {1.0} else {-1.0};
    let level=|b:u8,c:u8| sign(b)*if c!=0 {QAM} else {3.0*QAM};
    match speed {
        0=>C{r:sign(bits[0]),i:0.0},
        1=>C{r:sign(bits[0])*SCALE,i:sign(bits[1])*SCALE},
        _=>C{r:level(bits[0],bits[1]),i:level(bits[2],bits[3])}
    }
}
/// One bounded, streaming FM transmission at 12 kHz (normal QPSK).
/// The DAC adapter interpolates to 48 kHz. Includes a 300 ms key-up guard.
pub struct Tx {
    h:[u8;14], code:[u8;TX_CODE_BYTES], rows:usize,
    buf:[i16;SYM], pos:usize, total:usize, sym:usize, n:usize,
}
impl Tx {
    #[inline(never)]
    pub fn new<const CAP: usize>(p:&Packet<CAP>)->Option<Self> {
        let n=p.len as usize;
        if n==0 || n>MAX_TX || n>CAP {return None;}
        let mut h=[0;14]; encode(&header(n,1),&mut h);
        let mut code=[0;TX_CODE_BYTES]; encode(p.data(),&mut code);
        let rows=symbols(n,1)*2;
        Some(Self {h,code,rows,buf:[0;SYM],pos:0,total:3600+GUARD+(5+symbols(n,1))*SYM,sym:usize::MAX,n})
    }
    #[inline(never)]
    fn make(&mut self,s:usize) {
        let mut a=[C::default();N];
        for i in 0..CARRIERS {
            let bin=FIRST+i;
            let v=if s<2 {
                if s==0 && bin%4!=0 {C::default()} else { C{r:preamble(i,s==1)*if s==0 {1.9}else{1.0},i:0.0} }
            } else {
                let (speed,sy,rows,code)=if s<5 {(0,s-2,3,&self.h[..])} else {(1,s-5,self.rows,&self.code[..])};
                if i%6==0 { C{r:pilot(s-2,i),i:0.0} }
                else {
                    let k=(sy*DATA+i-i/6-1)*(1usize<<speed);
                    let mut b=[0;4]; for (j,v) in b.iter_mut().enumerate().take(1usize<<speed) { *v=code_bit(code,perm(k+j,rows))^scramble(k+j); }
                    map(&b,speed)
                }
            };
            a[bin]=v; a[N-bin]=v.conj();
        }
        fft(&mut a,true);
        // Same per-symbol carrier ratios as Studio. Conservative peak
        // scaling avoids clipping the DAC/microphone path.
        let peak=a.iter().fold(0.0f32,|p,x|p.max(x.r.abs())).max(1.0);
        let amp=3900.0/peak;
        for i in 0..SYM { self.buf[i]=(a[(N-CP+i)%N].r*amp) as i16; }
        if s==0 {for i in 0..36 {self.buf[i]=(self.buf[i] as f32*(0.5-0.5*COS[i*N/72])) as i16;}}
        if s+1==5+symbols(self.n,1) {for i in 0..36 {let j=SYM-1-i;self.buf[j]=(self.buf[j] as f32*(0.5-0.5*COS[i*N/72])) as i16;}}
    }
    pub fn next_sample(&mut self)->Option<i16> {
        if self.pos>=self.total {return None;}
        let pos=self.pos; self.pos+=1;
        if pos<3600 || pos>=self.total-GUARD {return Some(0);}
        let at=pos-3600; let s=at/SYM;
        if s!=self.sym {self.make(s); self.sym=s;}
        Some(self.buf[at%SYM])
    }
}
// Soft Viterbi with bounded traceback; after a sufficiently long traceback the
// survivor paths converge. The final 48 bits are traced from terminated state 0.
fn viterbi(llr:&[u8],bytes:&mut [u8]) {
    let steps=bytes.len()*8+6;
    let mut hist=[0u64;TRACE]; let mut metric=[-30000i16;64]; metric[0]=0;
    let mut next=[0i16;64]; bytes.fill(0);
    for t in 0..steps {
        let mut choices=0u64;
        let l0=llr_get(llr,t*2); let l1=llr_get(llr,t*2+1);
        for (target,m) in next.iter_mut().enumerate() {
            let mut best=-32000; let mut pick=0;
            for k in 0..2 {
                let reg=(target*2+k) as u8;
                let val=metric[(reg&63) as usize]+(if parity(reg&0o133)!=0 {l0}else{-l0})+(if parity(reg&0o171)!=0 {l1}else{-l1});
                if val>best {best=val;pick=k;}
            }
            *m=best; choices|=(pick as u64)<<target;
        }
        let (mut st,top)=next.iter().copied().enumerate().max_by_key(|&(_,v)|v).unwrap();
        for (a,b) in metric.iter_mut().zip(next) {*a=(b-top).max(-30000);}
        hist[t%TRACE]=choices;
        if t+1>=TRACE {
            for j in (t+2-TRACE..=t).rev() {st=((st*2)&63)|((hist[j%TRACE]>>st)&1) as usize;}
            let i=t+1-TRACE;
            if i<bytes.len()*8 {bytes[i/8]|=((st>>5) as u8)<<(7-i%8);}
        }
    }
    let mut st=0usize;
    for i in (steps.saturating_sub(TRACE-1)..steps).rev() {
        if i<bytes.len()*8 { bytes[i/8]|=((st>>5) as u8)<<(7-i%8); }
        st=((st*2)&63)|((hist[i%TRACE]>>st)&1) as usize;
    }
}
/// Streaming sync by normalized correlation with the known second preamble.
/// No CFO correction: this implementation is for demodulated FM audio only.
pub struct Rx {
    ring:[i16;2*(SYM+16)], at:usize, count:usize, peak:f32, age:u8, energy:i64, screens:u32, fulls:u32,
    buf:[i16;SYM], used:usize, phase:u8, index:usize, speed:u8, len:usize,
    llr:[u8;LLR_BYTES], first:i16, have_first:bool,
}
impl Rx {
    pub const fn new()->Self {Self{ring:[0;2*(SYM+16)],at:0,count:0,peak:0.0,age:0,energy:0,screens:0,fulls:0,buf:[0;SYM],used:0,phase:0,index:0,speed:0,len:0,llr:[0;LLR_BYTES],first:0,have_first:false}}
    /// Initialize directly in the shared decoder slot. Every field is an integer,
    /// float, bool or array thereof; zero is valid for each (including padding).
    /// Avoid a large temporary on the DSP interrupt's stack.
    pub fn init_in(dst: &mut core::mem::MaybeUninit<Self>) {
        // SAFETY: all fields have a valid all-zero representation.
        unsafe { core::ptr::write_bytes(dst.as_mut_ptr(), 0, 1); }
    }
    /// A packet is being received (sync locked, header or body in progress).
    pub fn busy(&self)->bool {self.phase!=0}
    /// Sync-search work done: (screen correlations, full correlations).
    /// In noise the second number stays near zero; that is the point.
    pub fn correlations(&self)->(u32,u32) {(self.screens,self.fulls)}
    pub fn reset(&mut self) {self.ring=[0;2*(SYM+16)];self.at=0;self.phase=0;self.peak=0.0;self.age=0;self.count=0;self.energy=0;self.used=0;self.index=0;self.have_first=false;}
    pub fn feed24(&mut self, data:&[i16], mut found:impl FnMut(&Packet)) {
        for &x in data {
            if self.have_first {self.have_first=false;self.push(((x as i32+self.first as i32)/2) as i16,&mut found);}
            else {self.first=x;self.have_first=true;}
        }
    }
    fn lock(&mut self) {
        self.phase=1; self.index=0; self.used=self.age as usize; self.llr[..80].fill(0);
        for i in 0..self.used {self.buf[i]=self.ring[(self.at+SYM+16-self.used+i)%(SYM+16)];}
        self.peak=0.0;self.age=0;
    }
    pub fn push(&mut self,x:i16,found:&mut impl FnMut(&Packet)) {
        if self.phase==0 {
            // Running window energy (exact integer, no float drift): only a
            // silence gate. Raw FM noise is far above it, so in noise the
            // correlation below still runs -- cheaply, see there. It runs on
            // EVERY sample: the correlation peak is only ~1 sample wide
            // (score 0.455 at +-1 sample for a perfect signal, threshold
            // 0.42), so correlating every second sample misses the peak
            // whenever FM distortion drops it below ~0.92 -- the intermittent
            // decode seen on hardware.
            let old=self.ring[(self.at+16)%(SYM+16)] as i64;
            self.energy=(self.energy+(x as i64)*(x as i64)-old*old).max(0);
            self.ring[self.at]=x; self.ring[self.at+SYM+16]=x; self.at=(self.at+1)%(SYM+16); self.count=self.count.saturating_add(1);
            if self.count<SYM {return;}
            if self.energy<=10000 {
                if self.peak>0.0 {self.age+=1;}
                if self.age>=12 {self.lock();}
                return;
            }
            // Two-stage integer correlation. The old code ran a 320-tap f32
            // correlation (with a float conversion per tap) on every sample;
            // raw FM noise is far above the silence gate, so it ran
            // continuously on the DSP task and starved the UI, worst at the
            // 24 MHz low-power clock. Now a 160-tap integer screen (every
            // second tap of the quantized template) runs per sample and the
            // full 320-tap integer correlation only when the screen passes.
            // The screen still runs on EVERY sample -- the peak is ~1 sample
            // wide, so sampling positions must not be skipped -- and its
            // threshold sits far below the worst screen score of any
            // lockable signal (simulated: >= 0.29 whenever the full score
            // reaches 0.42, under noise/clipping/emphasis), while noise
            // essentially never passes it. The full score and the 0.42 lock
            // threshold are unchanged (quantization moves the score by
            // < 0.002 in simulation).
            self.screens=self.screens.wrapping_add(1);
            let start=(self.at+16)%(SYM+16);
            let w=&self.ring[start..start+SYM];
            let mut dot=0i32;
            for (i,&q) in Q2.iter().step_by(2).enumerate() {
                dot+=w[2*i] as i32*q as i32;
            }
            // Screen score uses the whole window's energy: the screened
            // taps hold about half of it, so 0.09 here is a 0.18 screen
            // score. One float compare per sample, no per-tap conversion.
            let d=dot as f32;
            if d*d>0.09*(self.energy as f32)*Q2_SUB_ENERGY {
                self.fulls=self.fulls.wrapping_add(1);
                let mut dot=0i32;
                for (i,&q) in Q2.iter().enumerate() {
                    dot+=w[i] as i32*q as i32;
                }
                let d=dot as f32;
                let score=d*d/((self.energy as f32)*Q2_ENERGY);
                if score>0.42 && score>self.peak {self.peak=score;self.age=0;}
                else if self.peak>0.0 {self.age+=1;}
            } else if self.peak>0.0 {self.age+=1;}
            if self.age>=12 {self.lock();}
            return;
        }
        self.buf[self.used]=x; self.used+=1;
        if self.used<SYM {return;}
        self.used=0;
        let speed=if self.phase==1 {0}else{self.speed};
        let syms=if self.phase==1 {3}else{symbols(self.len,speed)};
        self.decode_symbol(speed,syms,if self.phase==1{self.index}else{self.index+3});
        self.index+=1;
        if self.index<syms {return;}
        if self.phase==1 {
            let mut h=[0u8;5]; viterbi(&self.llr,&mut h);
            let len=((h[1]&63) as usize)<<6 | (h[2]>>2) as usize;
            let speed=h[1]>>6;
            if h[0]!=0x4a || speed>2 || len==0 || len>MAX_PACKET || crc16(&h[..3]).to_be_bytes()!=h[3..] {self.reset();return;}
            self.phase=2;self.index=0;self.speed=speed;self.len=len;
        } else {
            let mut p=Packet::empty();p.len=self.len as u16;
            viterbi(&self.llr,&mut p.bytes[..self.len]);
            if message(&p).is_some() {found(&p);}
            self.reset();
        }
    }
    #[inline(never)]
    fn decode_symbol(&mut self,speed:u8,syms:usize,pilot_index:usize) {
        let mut a=[C::default();N];
        for (c,&s) in a.iter_mut().zip(&self.buf[CP..]) {c.r=s as f32;}
        fft(&mut a,false);
        for i in 0..CARRIERS {
            if i%6==0 {continue;}
            let lo=i/6*6;let hi=lo+6;let t=(i-lo) as f32/6.0;
            let l=a[FIRST+lo].scale(pilot(pilot_index,lo));
            let h=a[FIRST+hi].scale(pilot(pilot_index,hi));
            let chan=C{r:l.r+(h.r-l.r)*t,i:l.i+(h.i-l.i)*t};
            let eq=a[FIRST+i].mul(chan.conj()).scale(1.0/chan.pow().max(1.0));
            let mut llr=[eq.r,eq.i,0.0,0.0];
            if speed==2 {llr=[eq.r,2.0*QAM-eq.r.abs(),eq.i,2.0*QAM-eq.i.abs()];}
            let k=(self.index*DATA+i-i/6-1)*(1usize<<speed);
            let rows=syms*(1usize<<speed);
            for (j,&v) in llr.iter().enumerate().take(1usize<<speed) {
                let at=perm(k+j,rows);
                llr_put(&mut self.llr,at,((v*20.0).clamp(-30.0,30.0) as i8)*if scramble(k+j)!=0 {-1}else{1});
            }
        }
    }
}
impl Default for Rx {fn default()->Self {Self::new()}}

static COS: [f32; 256] = [
    1.00000000e+00, 9.99698819e-01, 9.98795456e-01, 9.97290457e-01, 9.95184727e-01, 9.92479535e-01, 9.89176510e-01, 9.85277642e-01,
    9.80785280e-01, 9.75702130e-01, 9.70031253e-01, 9.63776066e-01, 9.56940336e-01, 9.49528181e-01, 9.41544065e-01, 9.32992799e-01,
    9.23879533e-01, 9.14209756e-01, 9.03989293e-01, 8.93224301e-01, 8.81921264e-01, 8.70086991e-01, 8.57728610e-01, 8.44853565e-01,
    8.31469612e-01, 8.17584813e-01, 8.03207531e-01, 7.88346428e-01, 7.73010453e-01, 7.57208847e-01, 7.40951125e-01, 7.24247083e-01,
    7.07106781e-01, 6.89540545e-01, 6.71558955e-01, 6.53172843e-01, 6.34393284e-01, 6.15231591e-01, 5.95699304e-01, 5.75808191e-01,
    5.55570233e-01, 5.34997620e-01, 5.14102744e-01, 4.92898192e-01, 4.71396737e-01, 4.49611330e-01, 4.27555093e-01, 4.05241314e-01,
    3.82683432e-01, 3.59895037e-01, 3.36889853e-01, 3.13681740e-01, 2.90284677e-01, 2.66712757e-01, 2.42980180e-01, 2.19101240e-01,
    1.95090322e-01, 1.70961889e-01, 1.46730474e-01, 1.22410675e-01, 9.80171403e-02, 7.35645636e-02, 4.90676743e-02, 2.45412285e-02,
    6.12323400e-17, -2.45412285e-02, -4.90676743e-02, -7.35645636e-02, -9.80171403e-02, -1.22410675e-01, -1.46730474e-01, -1.70961889e-01,
    -1.95090322e-01, -2.19101240e-01, -2.42980180e-01, -2.66712757e-01, -2.90284677e-01, -3.13681740e-01, -3.36889853e-01, -3.59895037e-01,
    -3.82683432e-01, -4.05241314e-01, -4.27555093e-01, -4.49611330e-01, -4.71396737e-01, -4.92898192e-01, -5.14102744e-01, -5.34997620e-01,
    -5.55570233e-01, -5.75808191e-01, -5.95699304e-01, -6.15231591e-01, -6.34393284e-01, -6.53172843e-01, -6.71558955e-01, -6.89540545e-01,
    -7.07106781e-01, -7.24247083e-01, -7.40951125e-01, -7.57208847e-01, -7.73010453e-01, -7.88346428e-01, -8.03207531e-01, -8.17584813e-01,
    -8.31469612e-01, -8.44853565e-01, -8.57728610e-01, -8.70086991e-01, -8.81921264e-01, -8.93224301e-01, -9.03989293e-01, -9.14209756e-01,
    -9.23879533e-01, -9.32992799e-01, -9.41544065e-01, -9.49528181e-01, -9.56940336e-01, -9.63776066e-01, -9.70031253e-01, -9.75702130e-01,
    -9.80785280e-01, -9.85277642e-01, -9.89176510e-01, -9.92479535e-01, -9.95184727e-01, -9.97290457e-01, -9.98795456e-01, -9.99698819e-01,
    -1.00000000e+00, -9.99698819e-01, -9.98795456e-01, -9.97290457e-01, -9.95184727e-01, -9.92479535e-01, -9.89176510e-01, -9.85277642e-01,
    -9.80785280e-01, -9.75702130e-01, -9.70031253e-01, -9.63776066e-01, -9.56940336e-01, -9.49528181e-01, -9.41544065e-01, -9.32992799e-01,
    -9.23879533e-01, -9.14209756e-01, -9.03989293e-01, -8.93224301e-01, -8.81921264e-01, -8.70086991e-01, -8.57728610e-01, -8.44853565e-01,
    -8.31469612e-01, -8.17584813e-01, -8.03207531e-01, -7.88346428e-01, -7.73010453e-01, -7.57208847e-01, -7.40951125e-01, -7.24247083e-01,
    -7.07106781e-01, -6.89540545e-01, -6.71558955e-01, -6.53172843e-01, -6.34393284e-01, -6.15231591e-01, -5.95699304e-01, -5.75808191e-01,
    -5.55570233e-01, -5.34997620e-01, -5.14102744e-01, -4.92898192e-01, -4.71396737e-01, -4.49611330e-01, -4.27555093e-01, -4.05241314e-01,
    -3.82683432e-01, -3.59895037e-01, -3.36889853e-01, -3.13681740e-01, -2.90284677e-01, -2.66712757e-01, -2.42980180e-01, -2.19101240e-01,
    -1.95090322e-01, -1.70961889e-01, -1.46730474e-01, -1.22410675e-01, -9.80171403e-02, -7.35645636e-02, -4.90676743e-02, -2.45412285e-02,
    -1.83697020e-16, 2.45412285e-02, 4.90676743e-02, 7.35645636e-02, 9.80171403e-02, 1.22410675e-01, 1.46730474e-01, 1.70961889e-01,
    1.95090322e-01, 2.19101240e-01, 2.42980180e-01, 2.66712757e-01, 2.90284677e-01, 3.13681740e-01, 3.36889853e-01, 3.59895037e-01,
    3.82683432e-01, 4.05241314e-01, 4.27555093e-01, 4.49611330e-01, 4.71396737e-01, 4.92898192e-01, 5.14102744e-01, 5.34997620e-01,
    5.55570233e-01, 5.75808191e-01, 5.95699304e-01, 6.15231591e-01, 6.34393284e-01, 6.53172843e-01, 6.71558955e-01, 6.89540545e-01,
    7.07106781e-01, 7.24247083e-01, 7.40951125e-01, 7.57208847e-01, 7.73010453e-01, 7.88346428e-01, 8.03207531e-01, 8.17584813e-01,
    8.31469612e-01, 8.44853565e-01, 8.57728610e-01, 8.70086991e-01, 8.81921264e-01, 8.93224301e-01, 9.03989293e-01, 9.14209756e-01,
    9.23879533e-01, 9.32992799e-01, 9.41544065e-01, 9.49528181e-01, 9.56940336e-01, 9.63776066e-01, 9.70031253e-01, 9.75702130e-01,
    9.80785280e-01, 9.85277642e-01, 9.89176510e-01, 9.92479535e-01, 9.95184727e-01, 9.97290457e-01, 9.98795456e-01, 9.99698819e-01,
];
static SIN: [f32; 256] = [
    0.00000000e+00, 2.45412285e-02, 4.90676743e-02, 7.35645636e-02, 9.80171403e-02, 1.22410675e-01, 1.46730474e-01, 1.70961889e-01,
    1.95090322e-01, 2.19101240e-01, 2.42980180e-01, 2.66712757e-01, 2.90284677e-01, 3.13681740e-01, 3.36889853e-01, 3.59895037e-01,
    3.82683432e-01, 4.05241314e-01, 4.27555093e-01, 4.49611330e-01, 4.71396737e-01, 4.92898192e-01, 5.14102744e-01, 5.34997620e-01,
    5.55570233e-01, 5.75808191e-01, 5.95699304e-01, 6.15231591e-01, 6.34393284e-01, 6.53172843e-01, 6.71558955e-01, 6.89540545e-01,
    7.07106781e-01, 7.24247083e-01, 7.40951125e-01, 7.57208847e-01, 7.73010453e-01, 7.88346428e-01, 8.03207531e-01, 8.17584813e-01,
    8.31469612e-01, 8.44853565e-01, 8.57728610e-01, 8.70086991e-01, 8.81921264e-01, 8.93224301e-01, 9.03989293e-01, 9.14209756e-01,
    9.23879533e-01, 9.32992799e-01, 9.41544065e-01, 9.49528181e-01, 9.56940336e-01, 9.63776066e-01, 9.70031253e-01, 9.75702130e-01,
    9.80785280e-01, 9.85277642e-01, 9.89176510e-01, 9.92479535e-01, 9.95184727e-01, 9.97290457e-01, 9.98795456e-01, 9.99698819e-01,
    1.00000000e+00, 9.99698819e-01, 9.98795456e-01, 9.97290457e-01, 9.95184727e-01, 9.92479535e-01, 9.89176510e-01, 9.85277642e-01,
    9.80785280e-01, 9.75702130e-01, 9.70031253e-01, 9.63776066e-01, 9.56940336e-01, 9.49528181e-01, 9.41544065e-01, 9.32992799e-01,
    9.23879533e-01, 9.14209756e-01, 9.03989293e-01, 8.93224301e-01, 8.81921264e-01, 8.70086991e-01, 8.57728610e-01, 8.44853565e-01,
    8.31469612e-01, 8.17584813e-01, 8.03207531e-01, 7.88346428e-01, 7.73010453e-01, 7.57208847e-01, 7.40951125e-01, 7.24247083e-01,
    7.07106781e-01, 6.89540545e-01, 6.71558955e-01, 6.53172843e-01, 6.34393284e-01, 6.15231591e-01, 5.95699304e-01, 5.75808191e-01,
    5.55570233e-01, 5.34997620e-01, 5.14102744e-01, 4.92898192e-01, 4.71396737e-01, 4.49611330e-01, 4.27555093e-01, 4.05241314e-01,
    3.82683432e-01, 3.59895037e-01, 3.36889853e-01, 3.13681740e-01, 2.90284677e-01, 2.66712757e-01, 2.42980180e-01, 2.19101240e-01,
    1.95090322e-01, 1.70961889e-01, 1.46730474e-01, 1.22410675e-01, 9.80171403e-02, 7.35645636e-02, 4.90676743e-02, 2.45412285e-02,
    1.22464680e-16, -2.45412285e-02, -4.90676743e-02, -7.35645636e-02, -9.80171403e-02, -1.22410675e-01, -1.46730474e-01, -1.70961889e-01,
    -1.95090322e-01, -2.19101240e-01, -2.42980180e-01, -2.66712757e-01, -2.90284677e-01, -3.13681740e-01, -3.36889853e-01, -3.59895037e-01,
    -3.82683432e-01, -4.05241314e-01, -4.27555093e-01, -4.49611330e-01, -4.71396737e-01, -4.92898192e-01, -5.14102744e-01, -5.34997620e-01,
    -5.55570233e-01, -5.75808191e-01, -5.95699304e-01, -6.15231591e-01, -6.34393284e-01, -6.53172843e-01, -6.71558955e-01, -6.89540545e-01,
    -7.07106781e-01, -7.24247083e-01, -7.40951125e-01, -7.57208847e-01, -7.73010453e-01, -7.88346428e-01, -8.03207531e-01, -8.17584813e-01,
    -8.31469612e-01, -8.44853565e-01, -8.57728610e-01, -8.70086991e-01, -8.81921264e-01, -8.93224301e-01, -9.03989293e-01, -9.14209756e-01,
    -9.23879533e-01, -9.32992799e-01, -9.41544065e-01, -9.49528181e-01, -9.56940336e-01, -9.63776066e-01, -9.70031253e-01, -9.75702130e-01,
    -9.80785280e-01, -9.85277642e-01, -9.89176510e-01, -9.92479535e-01, -9.95184727e-01, -9.97290457e-01, -9.98795456e-01, -9.99698819e-01,
    -1.00000000e+00, -9.99698819e-01, -9.98795456e-01, -9.97290457e-01, -9.95184727e-01, -9.92479535e-01, -9.89176510e-01, -9.85277642e-01,
    -9.80785280e-01, -9.75702130e-01, -9.70031253e-01, -9.63776066e-01, -9.56940336e-01, -9.49528181e-01, -9.41544065e-01, -9.32992799e-01,
    -9.23879533e-01, -9.14209756e-01, -9.03989293e-01, -8.93224301e-01, -8.81921264e-01, -8.70086991e-01, -8.57728610e-01, -8.44853565e-01,
    -8.31469612e-01, -8.17584813e-01, -8.03207531e-01, -7.88346428e-01, -7.73010453e-01, -7.57208847e-01, -7.40951125e-01, -7.24247083e-01,
    -7.07106781e-01, -6.89540545e-01, -6.71558955e-01, -6.53172843e-01, -6.34393284e-01, -6.15231591e-01, -5.95699304e-01, -5.75808191e-01,
    -5.55570233e-01, -5.34997620e-01, -5.14102744e-01, -4.92898192e-01, -4.71396737e-01, -4.49611330e-01, -4.27555093e-01, -4.05241314e-01,
    -3.82683432e-01, -3.59895037e-01, -3.36889853e-01, -3.13681740e-01, -2.90284677e-01, -2.66712757e-01, -2.42980180e-01, -2.19101240e-01,
    -1.95090322e-01, -1.70961889e-01, -1.46730474e-01, -1.22410675e-01, -9.80171403e-02, -7.35645636e-02, -4.90676743e-02, -2.45412285e-02,
];
// The second preamble's waveform, quantized x2 to i8 for integer
// correlation (values -81..98). Named static: DSP-task data stays in
// Ferrite's zero-wait flash.
static Q2: [i8; 320] = [
    4, 1, -6, -7, -1, 4, 2, -4, -4, 3, 6, 2, -4, -5, 1, 5,
    -1, -13, -16, -4, 18, 33, 28, 7, -14, -21, -14, -5, -3, -7, -9, -5,
    2, 4, 2, 1, 4, 7, 8, 6, 4, 3, 3, 2, 0, -3, -8, -15,
    -17, -8, 9, 20, 15, 0, -11, -8, 2, 5, -2, -7, -3, 5, 7, 0,
    -4, 0, 7, 5, -3, -7, -2, 5, 2, -8, -11, 0, 15, 20, 9, -8,
    -17, -15, -8, -3, 0, 2, 3, 3, 4, 6, 8, 7, 4, 1, 2, 4,
    2, -5, -9, -7, -3, -5, -14, -21, -14, 7, 28, 33, 18, -4, -16, -13,
    -1, 5, 1, -5, -4, 2, 6, 3, -4, -4, 2, 4, -1, -7, -6, 1,
    4, -2, -7, -2, 12, 17, 6, -12, -19, -10, 3, 7, 3, 3, 8, 10,
    5, -1, 1, 6, 3, -7, -12, -6, 0, -7, -20, -20, -5, 6, -6, -24,
    -10, 46, 98, 91, 20, -58, -81, -48, -5, 4, -11, -18, -5, 11, 11, 1,
    -2, 7, 15, 10, 1, 0, 8, 11, 5, -3, -2, 4, 8, 2, -9, -17,
    -20, -17, -9, 2, 8, 4, -2, -3, 5, 11, 8, 0, 1, 10, 15, 7,
    -2, 1, 11, 11, -5, -18, -11, 4, -5, -48, -81, -58, 20, 91, 98, 46,
    -10, -24, -6, 6, -5, -20, -20, -7, 0, -6, -12, -7, 3, 6, 1, -1,
    5, 10, 8, 3, 3, 7, 3, -10, -19, -12, 6, 17, 12, -2, -7, -2,
    4, 1, -6, -7, -1, 4, 2, -4, -4, 3, 6, 2, -4, -5, 1, 5,
    -1, -13, -16, -4, 18, 33, 28, 7, -14, -21, -14, -5, -3, -7, -9, -5,
    2, 4, 2, 1, 4, 7, 8, 6, 4, 3, 3, 2, 0, -3, -8, -15,
    -17, -8, 9, 20, 15, 0, -11, -8, 2, 5, -2, -7, -3, 5, 7, 0,
];
const Q2_ENERGY: f32 = 93632.0;
const Q2_SUB_ENERGY: f32 = 46686.0;

#[cfg(test)]
mod memory_tests {
    use super::*;
    #[test]
    fn packed_soft_metrics_preserve_every_value_and_neighbor() {
        let mut p = [0u8; LLR_BYTES];
        for i in 0..MAX_CODE {
            llr_put(&mut p, i, (i % 61) as i8 - 30);
        }
        for i in 0..MAX_CODE {
            assert_eq!(llr_get(&p, i), (i % 61) as i16 - 30);
        }
        assert!(core::mem::size_of::<Rx>() <= 8500);
        assert!(core::mem::size_of::<Tx>() <= 1024);
    }
}
