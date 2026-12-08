// Stylized permanent tooth silhouettes for selection, not diagnostic anatomy.
pub fn svg(n:u8,active:bool,lower:bool)->String{
    let (outline,groove)=match n%10{
        1|2=>("M13 5 Q20 2 27 5 L29 17 Q28 23 25 27 L22 38 Q20 43 18 38 L15 27 Q11 22 11 17Z","M15 12 Q20 15 25 12"),
        3=>("M10 15 Q12 7 20 3 Q28 7 30 15 Q30 22 25 27 L22 40 Q20 44 18 40 L15 27 Q10 22 10 15Z","M14 15 L20 11 L26 15"),
        4|5=>("M8 11 Q9 4 16 5 Q20 1 24 5 Q31 4 32 11 L32 19 Q30 24 25 27 L22 39 Q20 44 18 39 L15 27 Q10 24 8 19Z","M13 12 Q20 8 27 12 M20 9 V19"),
        _=>("M5 10 Q7 3 14 5 Q20 1 26 5 Q33 3 35 10 L35 20 Q33 25 29 27 L28 38 Q26 43 24 38 L20 29 L16 38 Q14 43 12 38 L11 27 Q7 25 5 20Z","M11 12 Q20 7 29 12 M20 8 V21 M12 18 L28 18")
    };
    let (fill,stroke)=if active{("#ffffff","#12535b")}else{("#f6f7f8","#667985")};
    let transform=if lower{"translate(0 46) scale(1 -1)"}else{""};
    format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 40 46'><g transform='{transform}'><path d='{outline}' fill='{fill}' stroke='{stroke}' stroke-width='1.5' stroke-linejoin='round'/><path d='{groove}' fill='none' stroke='{stroke}' stroke-width='1.2' stroke-linecap='round'/></g></svg>")
}
#[cfg(test)]mod tests{#[test]fn silhouettes(){for n in [11,13,14,18,31,48]{assert!(super::svg(n,false,n>30).contains("<path"));}}}
