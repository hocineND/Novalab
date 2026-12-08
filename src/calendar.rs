//! Gregorian calendar, French presentation, ISO persistence.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Target{Order,Reception,Revision,Agenda}
#[derive(Debug,Clone,Copy)]
pub struct Calendar{pub target:Target,pub year:i32,pub month:u32}
pub const MONTHS:[&str;12]=["Janvier","Février","Mars","Avril","Mai","Juin","Juillet","Août","Septembre","Octobre","Novembre","Décembre"];
pub fn days(y:i32,m:u32)->u32{match m{1|3|5|7|8|10|12=>31,4|6|9|11=>30,2 if y%4==0&&(y%100!=0||y%400==0)=>29,2=>28,_=>0}}
pub fn weekday(y:i32,m:u32)->u32{
    // Monday = 0, Gregorian calendar.
    let t=[0,3,2,5,0,3,5,1,4,6,2,4];let y=if m<3{y-1}else{y};
    ((y+y/4-y/100+y/400+t[(m-1) as usize]+1+6)%7) as u32
}
impl Calendar{
    pub fn from_date(target:Target,date:&str)->Option<Self>{
        let iso=crate::order_tools::iso_date(date)?;
        if iso.is_empty(){return None;}
        Some(Self{target,year:iso[..4].parse().ok()?,month:iso[5..7].parse().ok()?})
    }
    pub fn shift(&mut self,delta:i32){let n=(self.year*12+self.month as i32-1+delta.clamp(-12,12)).clamp(12,9999*12+11);self.year=n/12;self.month=(n%12+1) as u32;}
    pub fn date(&self,day:u32)->Option<String>{(day>0&&day<=days(self.year,self.month)).then(||format!("{day:02}/{:02}/{:04}",self.month,self.year))}
}
#[cfg(test)]mod tests{use super::*;#[test]fn calendar(){assert_eq!(weekday(2026,12),1);assert_eq!(weekday(2024,1),0);assert_eq!(days(2024,2),29);assert_eq!(days(2100,2),28);let mut c=Calendar::from_date(Target::Order,"08/12/2026").unwrap();c.shift(1);assert_eq!(c.date(1).as_deref(),Some("01/01/2027"));c.shift(-1);assert_eq!(c.month,12);assert!(c.date(32).is_none());}}
