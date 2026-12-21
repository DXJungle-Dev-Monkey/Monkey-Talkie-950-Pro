//! DX Jungle JL1 FM terminal -- MENU 0 3 9.
use super::{Cx,Hints,View,shared::*};
use crate::{App,Screen,hints,chan::ChannelStore,jl1::{Kind,TEMPLATES},keys::{KeyEvent,Press}};
use ferrite_core::{keys::Key,jl1::MAX_TEXT};
use ferrite_ui::{assets::*,gfx::*,panel::Panel,text::Buf,widgets as w};

#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
pub struct Jl1 {
    page:u8, // 0 terminal; 1 menu (1 log, 2 free text, 3 CQ, 4 quick send); 2 message edit; 3 frequency entry; 4 quick send list
    pick:u8,
    quick:u8, // the selected template, 0-15
    qdigit:u8, // a typed first digit + 1 (01-16), 0 none
    last:u8,
    tapped:u32,
    letters:u8,
    digits:u8,
    freq:u32,
}
crate::screens::shared::mix_fields!(Jl1 { page, pick, quick, qdigit, last, tapped, letters, digits, freq });
impl Jl1 {
    fn terminal()->Self {Self{page:0,pick:0,quick:0,qdigit:0,last:0,tapped:0,letters:0,digits:0,freq:0}}
    fn set(self,app:&mut App) {app.screen=Screen::Jl1(self);}
}
pub fn open(app:&mut App)->Screen {
    if !app.jl1_enter() {return app.screen;}
    Screen::Jl1(Jl1::terminal())
}
impl View for Jl1 {
    fn name(self)->&'static str {"JL1 Tool"}
    fn own_arrows(self)->bool {true}
    fn own_side1(self)->bool {true}
    fn ptt(self,app:&mut App,down:bool) {
        if !down || app.jl1.busy {return;}
        // On the terminal PTT opens the menu; in Quick Send it sends the
        // favourite at once (the list's * marks it).
        if self.page==0 {Self{page:1,..self}.set(app);}
        else if self.page==4 && app.jl1_request(Kind::Quick(app.jl1_fav())) {Self::terminal().set(app);}
    }
    fn knob(self,app:&mut App,d:i32,_:&impl ChannelStore) {
        if app.jl1.busy {return;}
        if self.page==1 {Self{pick:(self.pick as i32+d).rem_euclid(4) as u8,..self}.set(app);}
        if self.page==4 {Self{quick:(self.quick as i32+d).rem_euclid(16) as u8,qdigit:0,..self}.set(app);}
        if self.page==0 {
            let f=(app.jl1.freq as i64+1250*d as i64).clamp(0,u32::MAX as i64) as u32;
            app.jl1_freq(f);
        }
    }
    fn key(mut self,app:&mut App,e:KeyEvent,st:&impl ChannelStore) {
        use Press::*;
        if app.jl1.busy {if (e.key,e.press)==(Key::Exit,Short){app.jl1.stop=true;}return;}
        if !matches!(e.press,Short|Repeat){return;}
        match (self.page,e.key) {
            (0,Key::Menu)=>{Self{page:1,..self}.set(app);}
            (0,Key::Hash)=>Self{page:3,digits:0,freq:0,..self}.set(app),
            (0,Key::Left|Key::Up)=>self.knob(app,-1,st),
            (0,Key::Right|Key::Down)=>self.knob(app,1,st),
            (0,Key::Exit)=>{app.jl1_close();app.back();}
            (1,Key::Exit)=>Self::terminal().set(app),
            (1,Key::Up|Key::Left)=>self.knob(app,-1,st),
            (1,Key::Down|Key::Right)=>self.knob(app,1,st),
            (1,Key::Digit(d)) if (1..=4).contains(&d)=>Self{pick:d-1,..self}.set(app),
            (1,Key::Menu) if self.pick==0=>{
                // Event Log behind the tool: it stays open and decoding (jl1_kept), BACK returns here.
                app.jl1.log_open=true;app.jl1.unseen=0;app.jl1.version=app.jl1.version.wrapping_add(1);
                app.push_back();app.screen=Screen::Log(super::log::Log::jl1());
            }
            (1,Key::Menu) if self.pick==1=>Self{page:2,last:0,..self}.set(app),
            (1,Key::Menu) if self.pick==2=>{if app.jl1_request(Kind::Cq){Self::terminal().set(app);}}
            (1,Key::Menu)=>Self{page:4,quick:app.jl1_fav(),qdigit:0,..self}.set(app),
            (4,Key::Exit) if self.qdigit!=0=>Self{qdigit:0,..self}.set(app),
            (4,Key::Exit)=>Self{page:1,pick:3,..self}.set(app),
            (4,Key::Up|Key::Left)=>self.knob(app,-1,st),
            (4,Key::Down|Key::Right)=>self.knob(app,1,st),
            (4,Key::Star)=>{app.jl1_set_fav(self.quick);self.set(app);}
            (4,Key::Menu)=>{if app.jl1_request(Kind::Quick(self.quick)){Self::terminal().set(app);}}
            (4,Key::Digit(d)) if d<10=>{
                if self.qdigit==0 {Self{qdigit:d+1,..self}.set(app);}
                else {
                    let n=(self.qdigit-1)*10+d;
                    if (1..=16).contains(&n) {Self{quick:n-1,qdigit:0,..self}.set(app);}
                    else {Self{qdigit:d+1,..self}.set(app);}
                }
            }
            (2,Key::Menu)=>{if app.jl1_request(Kind::Free){Self::terminal().set(app);}}
            (2,Key::Exit)=>{
                if app.jl1.len>0 {app.jl1.len-=1;self.last=0;self.set(app);}
                else {Self{page:1,..self}.set(app);}
            }
            (2,Key::Star)=>Self{letters:(self.letters+1)%3,last:0,..self}.set(app),
            (2,Key::Hash)=>{if (app.jl1.len as usize)<MAX_TEXT{app.jl1.draft[app.jl1.len as usize]=b' ';app.jl1.len+=1;}Self{last:0,..self}.set(app);}
            (2,Key::Digit(d)) if d<10=>{
                let chars=if self.letters==0 {super::text::UPPER[d as usize]}else if self.letters==1 {super::text::LOWER[d as usize]}else {&b"0123456789"[d as usize..=d as usize]};
                let n=app.jl1.len as usize;
                if self.last==d+1 && app.now.wrapping_sub(self.tapped)<1000 && n>0 && self.letters!=2 {
                    let i=chars.iter().position(|&x|x==app.jl1.draft[n-1]).unwrap_or(0);
                    app.jl1.draft[n-1]=chars[(i+1)%chars.len()];
                } else if n<MAX_TEXT {app.jl1.draft[n]=chars[0];app.jl1.len+=1;}
                self.last=d+1;self.tapped=app.now;self.set(app);
            }
            (3,Key::Digit(d)) if self.digits<6 && d<10=>Self{freq:self.freq*10+d as u32,digits:self.digits+1,..self}.set(app),
            (3,Key::Exit) if self.digits>0=>Self{freq:self.freq/10,digits:self.digits-1,..self}.set(app),
            (3,Key::Exit)=>Self::terminal().set(app),
            (3,Key::Menu) if self.digits==6=>{if app.jl1_freq(self.freq*100){Self::terminal().set(app);}}
            _=>{}
        }
    }
    fn hints(self,app:&App)->Hints {
        if app.jl1.busy {hints!("BACK" "Stop")} else {
            match self.page {
                1=>hints!(UD "Select","OK" "Choose","BACK" "Back"),
                4=>hints!(UD "Select","OK" "Send","*" "Favourite"),
                2=>hints!("*" "ABC/123","#" "Space","OK" "Send"),
                3=>hints!("0-9" "MHz","OK" "Set","BACK" "Del"),
                _=>hints!("PTT" "Menu","#" "Freq",LR "Tune"),
            }
        }
    }
    fn render(self,app:&mut App,lcd:&mut impl Panel,_:&Cx<impl ChannelStore>) {
        // Header and body redraw separately: a key press must not repaint
        // (and re-send over SPI) the frequency header as well.
        let head=Mix::new().h(&app.jl1.freq).h(&app.jl1_decoder_on()).get();
        if app.dirty(R_TOP,head){
            let mut f=Buf::<16>::new();
            super::lists::mhz_text(app.jl1.freq,&mut f); f.push(b" FM");
            ferrite_ui::canvas::banded(lcd,0,22,240,42,BG,|lcd|{
                lcd.text4(8,41,f.as_bytes(),&UI_15B,TEXT,BG);
                let sub:&[u8]=if app.jl1_decoder_on() {b"Decoder on C  |  raw audio"}else{b"DX Jungle  |  Broadcast"};
                lcd.text4(8,57,sub,&UI_12,SUB,BG);
                lcd.fill(0,63,240,1,LINE);
            });
        }
        // The carrier comes and goes with squelch noise on a raw FM channel; it must not repaint
        // the whole page over SPI each time (that made the tool feel slow, worst after the log,
        // whose regions it also had to repaint). It lives in its own small band below.
        let state=&app.jl1;
        let hash=Mix::new().h(&self).h(&state.version).h(&state.status).h(&state.len).h(&state.draft).h(&state.unseen).h(&app.jl1_decoder_on()).h(&app.set.jl1_fav).get();
        let body=app.dirty(R_PAGE,hash);
        if body {
        let s=&app.jl1;
        ferrite_ui::canvas::banded(lcd,0,64,240,234,BG,|lcd|{
            if self.page==1 {
                lcd.text4(8,86,b"JL1 actions",&UI_15B,TEXT,BG);
                // Filled selection row, as every other list (screens/lists.rs):
                // blue text alone is invisible in the night theme, where
                // BLUE and TEXT are the same ink. Nothing greys out: sending
                // is never refused for a carrier, it is only noted.
                let items:[&[u8];4]=[b"1  Event log",b"2  Free text",b"3  CQ",b"4  Quick send"];
                for (i,label) in items.iter().enumerate() {
                    let y=113+i as i32*30;
                    if self.pick==i as u8 { lcd.fill(0,y-19,240,28,BLUE); }
                    let fg=if self.pick==i as u8 {BLUE_FG}else{TEXT};
                    lcd.text4(8,y,label,&UI_15B,fg,if self.pick==i as u8 {BLUE}else{BG});
                }
                lcd.text4(8,263,app.set.callsign.as_bytes(),&UI_12,SUB,BG);
            } else if self.page==4 {
                lcd.text4(8,84,b"Quick send",&UI_15B,TEXT,BG);
                lcd.text4(8,102,b"PTT sends the * favourite",&UI_12,SUB,BG);
                // Seven rows of the sixteen, the window following the selection.
                let first=(self.quick as i32-3).clamp(0,9) as usize;
                for row in 0..7usize {
                    let i=first+row;
                    let y=128+row as i32*24;
                    let sel=self.quick as usize==i;
                    if sel {lcd.fill(0,y-17,240,23,BLUE);}
                    let mut b=Buf::<24>::new();
                    b.push(&[b'0'+((i+1)/10) as u8,b'0'+((i+1)%10) as u8,b' ']);b.push(TEMPLATES[i]);
                    if app.jl1_fav() as usize==i {b.push(b" *");}
                    lcd.text4(8,y,b.as_bytes(),&UI_15B,if sel {BLUE_FG}else{TEXT},if sel {BLUE}else{BG});
                }
                if self.qdigit!=0 {
                    let mut b=Buf::<8>::new();
                    let _=ufmt::uwrite!(b,"{}_",self.qdigit-1);
                    lcd.text4(200,84,b.as_bytes(),&UI_15B,BLUE,BG);
                }
            } else if self.page==2 {
                lcd.text4(8,84,b"Free text - one packet",&UI_15B,TEXT,BG);
                let mut b=Buf::<24>::new();
                let _=ufmt::uwrite!(b,"{}/{} chars",s.len,MAX_TEXT as u8);
                lcd.text4(8,106,b.as_bytes(),&UI_12,SUB,BG);
                super::log::wrap(lcd,8,131,224,210,&s.draft[..s.len as usize],TEXT);
                lcd.text4(8,231,[b"ABC" as &[u8],b"abc",b"123"][self.letters as usize],&UI_15B,BLUE,BG);
                lcd.text4(8,253,b"BACK deletes; OK sends",&UI_12,SUB,BG);
            } else if self.page==3 {
                lcd.text4(8,88,b"Frequency (MHz)",&UI_15B,TEXT,BG);
                lcd.text4(8,109,b"Enter 6 digits, e.g. 434750",&UI_12,SUB,BG);
                let mut b=Buf::<10>::new();let _=ufmt::uwrite!(b,"{}",self.freq);
                if self.digits!=0 {lcd.text4(8,145,b.as_bytes(),&DIG_28,TEXT,BG);}
                lcd.text4(8,179,b"VHF or UHF FM simplex",&UI_12,SUB,BG);
            } else {
                // Minimal live screen: status and a count only. Message texts live in the Event
                // Log (PTT menu, 1), so a received message costs no big redraw here.
                let mut b=Buf::<32>::new();
                if s.unseen>0 {let _=ufmt::uwrite!(b,"{} new in Event log",s.unseen);}
                else {let _=ufmt::uwrite!(b,"No new messages");}
                lcd.text4(8,136,b.as_bytes(),&UI_12,SUB,BG);
                lcd.text4(8,160,b"PTT: log / text / CQ / quick",&UI_12,DIM,BG);
                let raw:&[u8]=if app.jl1_decoder_on() {b"Raw audio, speaker muted"}else{b"Raw audio to decoder"};
                lcd.text4(8,182,raw,&UI_12,SUB,BG);
                if s.len>0 {
                    lcd.fill(0,250,240,1,LINE);
                    lcd.text4(8,266,b"Draft:",&UI_12B,SUB,BG);
                    lcd.text4(8,285,w::fit(&s.draft[..s.len as usize],&UI_12,224),&UI_12,SUB,BG);
                }
            }
        });
        }
        if self.page<=1 {
            let (carrier,status_n,busy)=(app.jl1.carrier,app.jl1.status,app.jl1.busy);
            let sh=Mix::new().h(&self.page).h(&carrier).h(&status_n).h(&busy).get();
            if body || app.dirty(R_NOTE,sh) {
                app.dirty(R_NOTE,sh);
                if self.page==0 {
                    let status:&[u8]=match status_n {1=>b"TX: sending...",2=>b"Sent (unconfirmed) - RX",3=>b"Stopped / refused - RX",4=>b"ACK received - RX",_=>if carrier {b"RX: carrier"}else{b"RX: listening"}};
                    let fg=if busy {RED}else if carrier {AMBER}else{TEXT};
                    ferrite_ui::canvas::banded(lcd,0,88,240,24,BG,|lcd|{
                        lcd.text4(8,106,status,&UI_15B,fg,BG);
                    });
                } else {
                    ferrite_ui::canvas::banded(lcd,0,228,240,24,BG,|lcd|{
                        if carrier {lcd.text4(8,243,b"Carrier on channel",&UI_12B,AMBER,BG);}
                    });
                }
            }
        }
    }
}
