// Original stylized silhouettes matching the provided FDI reference; not diagnostic anatomy.
pub fn svg(n:u8,active:bool,lower:bool)->String{
    let outline=match n%10{
        1=>"M12 5 Q20 1 28 5 L30 18 Q29 24 26 28 L22 41 Q20 45 18 41 L14 28 Q11 24 10 18 Z",
        2=>"M13 5 Q20 2 27 5 L29 17 Q28 23 25 27 L22 40 Q20 44 18 40 L15 27 Q12 23 11 17Z",
        3=>"M20 3 Q32 14 29 22 L25 30 L22 42 Q20 46 18 42 L15 30 L11 22 Q8 14 20 3Z",
        4|5=>"M8 11 Q9 4 16 6 Q20 1 24 6 Q31 4 32 11 L32 19 Q30 24 25 28 L22 41 Q20 45 18 41 L15 28 Q10 24 8 19Z",
        _=>"M5 10 Q7 3 14 5 Q20 1 26 5 Q33 3 35 10 L35 21 Q33 27 29 29 L28 40 Q26 45 24 40 L20 30 L16 40 Q14 45 12 40 L11 29 Q7 27 5 21Z"
    };
    let fill=if active{"#ffffff"}else{"#f6f7f8"};
    let stroke=if active{crate::ui::theme::art_color(false)}else{"#81929d".into()};
    let transform=if lower{"translate(0 46) scale(1 -1)"}else{""};
    format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 40 46'><g transform='{transform}'><path d='{outline}' fill='{fill}' stroke='{stroke}' stroke-width='1.5' stroke-linejoin='round'/></g></svg>")
}
#[cfg(test)]mod tests{#[test]fn silhouettes(){for n in [11,12,13,14,18,31,48]{assert!(super::svg(n,false,n>30).contains("<path"));}}}
