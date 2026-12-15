//! CSS's full-height 4px accent strip clipped to the outer card silhouette.
//! Do not use a rounded side border: its inner curve creates a hooked endcap.
use rune::{Color,El,col,el};
pub fn frame(key:impl Into<String>,radius:f32,surface:Color,accent:Color)->El{
    let key=key.into();
    let mut card=col().w_full().radius(radius).clip_rounded(radius).fill(surface);
    let mut strip=el().absolute(0.0,0.0).w(4.0).h_full().fill(accent).a11y_hidden();
    if !key.is_empty(){card=card.key(&key);strip=strip.key(format!("{key}-accent"));}
    card.child(strip)
}

#[cfg(test)]mod tests{
    use super::*;
    #[test]fn highlight_is_full_height_without_moving_content(){
        let mut rt=rune::Runtime::new((),|_:&(),_|col().child(frame("card",12.0,Color::BLACK,Color::WHITE).w(300.0).padding(17.0).child(el().key("content").w_full().h(80.0))),(400.0,200.0),rune::Env::new(true,1.0));rt.frame(0.0);
        assert_eq!(rt.presented("card").unwrap().0,[0.0,0.0,300.0,114.0]);
        assert_eq!(rt.presented("card-accent").unwrap().0,[0.0,0.0,4.0,114.0]);
        assert_eq!(rt.presented("content").unwrap().0,[17.0,17.0,266.0,80.0]);
    }
}
