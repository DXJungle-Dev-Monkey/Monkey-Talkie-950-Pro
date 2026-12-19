//! DX Jungle JL1 FM terminal -- MENU 0 3 9.
use super::{Cx,Hints,View,shared::*};
use crate::{App,Screen,hints,chan::ChannelStore,keys::{KeyEvent,Press}};
use ferrite_core::{keys::Key,jl1::MAX_TEXT};
use ferrite_ui::{assets::*,gfx::*,panel::Panel,text::Buf,widgets as w};

#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
pub struct Jl1 {
    page:u8, // 0 terminal; 1 choose; 2 message edit; 3 frequency entry
    pick:u8,
    last:u8,
    tapped:u32,
    letters:u8,
    digits:u8,
    freq:u32,
}
crate::screens::shared::mix_fields!(Jl1 { page, pick, last, tapped, letters, digits, freq });
impl Jl1 {
    fn terminal()->Self {Self{page:0,pick:0,last:0,tapped:0,letters:0,digits:0,freq:0}}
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
        if down && !app.jl1.busy && self.page==0 {Self{page:1,..self}.set(app);}
    }
    fn knob(self,app:&mut App,d:i32,_:&impl ChannelStore) {
        if app.jl1.busy {return;}
        if self.page==1 {Self{pick:(self.pick as i32+d).rem_euclid(2) as u8,..self}.set(app);}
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
            (1,Key::Digit(1))=>Self{pick:0,..self}.set(app),
            (1,Key::Digit(2))=>Self{pick:1,..self}.set(app),
            (1,Key::Menu) if self.pick==0=>{if app.jl1_request(true){Self::terminal().set(app);}}
            (1,Key::Menu)=>Self{page:2,last:0,..self}.set(app),
            (2,Key::Menu)=>{if app.jl1_request(false){Self::terminal().set(app);}}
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
                2=>hints!("*" "ABC/123","#" "Space","OK" "Send"),
                3=>hints!("0-9" "MHz","OK" "Set","BACK" "Del"),
                _=>hints!("PTT" "Send","#" "Freq",LR "Tune"),
            }
        }
    }
    fn render(self,app:&mut App,lcd:&mut impl Panel,_:&Cx<impl ChannelStore>) {
        // Header and body redraw separately: a key press must not repaint
        // (and re-send over SPI) the frequency header as well.
        let head=Mix::new().h(&app.jl1.freq).get();
        if app.dirty(R_TOP,head){
            let mut f=Buf::<16>::new();
            super::lists::mhz_text(app.jl1.freq,&mut f); f.push(b" FM");
            ferrite_ui::canvas::banded(lcd,0,22,240,42,BG,|lcd|{
                lcd.text4(8,41,f.as_bytes(),&UI_15B,TEXT,BG);
                lcd.text4(8,57,b"DX Jungle  |  Broadcast",&UI_12,SUB,BG);
                lcd.fill(0,63,240,1,LINE);
            });
        }
        let state=&app.jl1;
        let hash=Mix::new().h(&self).h(&state.version).h(&state.status).h(&state.len).h(&state.draft).get();
        if !app.dirty(R_PAGE,hash){return;}
        let s=&app.jl1;
        ferrite_ui::canvas::banded(lcd,0,64,240,234,BG,|lcd|{
            if self.page==1 {
                lcd.text4(8,86,b"Send to all stations",&UI_15B,TEXT,BG);
                // Filled selection row, as every other list (screens/lists.rs):
                // blue text alone is invisible in the night theme, where
                // BLUE and TEXT are the same ink.
                for (i,label,y) in [(0u8,&b"1  Callsign (CQ)"[..],113),(1,&b"2  Free text"[..],143)] {
                    if self.pick==i { lcd.fill(0,y-19,240,28,BLUE); }
                    lcd.text4(8,y,label,&UI_15B,if self.pick==i {BLUE_FG}else{TEXT},if self.pick==i {BLUE}else{BG});
                }
                lcd.text4(8,179,app.set.callsign.as_bytes(),&UI_12,SUB,BG);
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
                if s.history[0].is_none(){lcd.text4(8,91,b"Waiting for JL1 messages...",&UI_12,DIM,BG);}
                for (i,m) in s.history.iter().take(3).enumerate(){
                    if let Some(m)=m {
                        let y=72+(2-i) as i32*59;
                        lcd.text4(8,y+13,w::fit(m.name(),&UI_12B,224),&UI_12B,BLUE,BG);
                        super::log::wrap(lcd,8,y+29,224,y+59,m.text(),TEXT);
                    }
                }
                lcd.fill(0,250,240,1,LINE);
                let status:&[u8]=match s.status {1=>b"TX: sending...",2=>b"Sent (unconfirmed) - RX",3=>b"Stopped / refused - RX",_=>b"RX: listening"};
                lcd.text4(8,266,status,&UI_12B,if s.busy {RED}else{TEXT},BG);
                lcd.text4(8,285,w::fit(&s.draft[..s.len as usize],&UI_12,224),&UI_12,SUB,BG);
            }
        });
    }
}
