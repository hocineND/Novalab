pub(crate) fn date_valid(s: &str) -> bool {
    if s.is_empty() { return true; }
    let b=s.as_bytes();
    if b.len()!=10 || b[4]!=b'-' || b[7]!=b'-' || !b.iter().enumerate().all(|(i,x)| i==4 || i==7 || x.is_ascii_digit()) { return false; }
    let y=s[..4].parse::<u32>().unwrap_or(0);
    let m=s[5..7].parse::<u32>().unwrap_or(0);
    let d=s[8..].parse::<u32>().unwrap_or(0);
    let max=match m {1|3|5|7|8|10|12=>31,4|6|9|11=>30,2 if y%4==0 && (y%100!=0 || y%400==0)=>29,2=>28,_=>0};
    y>0 && d>0 && d<=max
}

pub(crate) fn month_valid(s:&str)->bool{
    if s.is_empty(){return true;}
    let b=s.as_bytes();
    b.len()==7&&b[4]==b'-'&&b.iter().enumerate().all(|(i,c)|i==4||c.is_ascii_digit())
        &&s[..4].parse::<u32>().is_ok_and(|year|year>0)
        &&s[5..].parse::<u32>().is_ok_and(|month|(1..=12).contains(&month))
}

pub(crate) fn quantity(s:&str)->Option<i64>{
    let s=s.trim().replace(',',".");
    let (w,f)=s.split_once('.').unwrap_or((&s,""));
    if w.is_empty() || !w.bytes().all(|b|b.is_ascii_digit()) || f.len()>3 || !f.bytes().all(|b|b.is_ascii_digit()){return None;}
    let whole=w.parse::<i64>().ok()?.checked_mul(1000)?;
    let frac=if f.is_empty(){0}else{f.parse::<i64>().ok()? * 10i64.pow(3-f.len() as u32)};
    whole.checked_add(frac)
}
pub(crate) fn quantity_label(n:i64)->String{
    let v=n.unsigned_abs();
    format!("{}{},{}",if n<0{"-"}else{""},v/1000,format!("{:03}",v%1000))
}

pub(crate) fn valid_time(s:&str)->bool{
    if s.is_empty(){return true;}
    let b=s.as_bytes();
    if b.len()!=5||b[2]!=b':'||!b.iter().enumerate().all(|(i,c)|i==2||c.is_ascii_digit()){return false;}
    s[..2].parse::<u8>().is_ok_and(|h|h<24)&&s[3..].parse::<u8>().is_ok_and(|m|m<60)
}
