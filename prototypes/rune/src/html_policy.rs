//! Shared HTML modes, separate from local-app preview and trusted media hosts.
pub const DOCUMENT:&str="http://threaddeck-preview.localhost/document";
pub const EMBED_PROTOCOL:&[u8]=b"THREADDECK_HTML_EMBED_V1";
#[derive(Clone,Copy,Debug,Default,PartialEq)]
pub enum Mode {#[default] Safe,Interactive,Mp4,Webm}
impl Mode {
    pub fn video_mime(self)->Option<&'static str>{match self{Self::Mp4=>Some("video/mp4"),Self::Webm=>Some("video/webm"),_=>None}}
    pub fn argument(self)->&'static str{match self{Self::Safe=>"safe",Self::Interactive=>"interactive",Self::Mp4=>"mp4",Self::Webm=>"webm"}}
    pub fn acknowledgement(self)->&'static [u8]{match self{Self::Safe=>b"ready\n",Self::Interactive=>b"interactive-ready\n",Self::Mp4|Self::Webm=>self.embedded_acknowledgement()}}
    pub fn embedded_acknowledgement(self)->&'static [u8]{match self{Self::Safe=>b"THREADDECK_HTML_EMBED_V1:safe\n",Self::Interactive=>b"THREADDECK_HTML_EMBED_V1:interactive\n",Self::Mp4=>b"THREADDECK_VIDEO_V1:mp4\n",Self::Webm=>b"THREADDECK_VIDEO_V1:webm\n"}}
    pub const fn csp(self)->&'static str{match self{
        Self::Mp4|Self::Webm=>"sandbox allow-scripts; default-src 'none'; media-src data:; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'none'; base-uri 'none'; form-action 'none'",
        Self::Safe=>"sandbox; default-src 'none'; script-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:; connect-src 'none'; frame-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'",
        Self::Interactive=>"sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline' 'unsafe-eval' https: http: data: blob:; style-src 'unsafe-inline' https: http: data:; img-src https: http: data: blob:; font-src https: http: data:; media-src https: http: data: blob:; connect-src https: http:; worker-src 'none'; frame-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'",
    }}
}
pub fn resource_allowed(mode:Mode,dashboard_port:u16,target:&str)->bool{
    if target==DOCUMENT{return true;}
    if let Some(mime)=mode.video_mime(){return target.starts_with(&format!("data:{mime};base64,"));}
    if mode!=Mode::Interactive{return false;}
    let Ok(url)=url::Url::parse(target)else{return false;};
    if matches!(url.scheme(),"data"|"blob"){return true;}
    if !matches!(url.scheme(),"http"|"https")||!url.username().is_empty()||url.password().is_some(){return false;}
    // Protect the dashboard even through DNS aliases/rebinding to loopback.
    if url.port_or_known_default().is_some_and(|port|port==dashboard_port||port==43127){return false;}
    match url.host(){
        Some(url::Host::Domain(host))=>{
            let host=host.trim_end_matches('.').to_ascii_lowercase();
            host.contains('.')&&!host.ends_with(".localhost")&&host!="localhost"&&!host.ends_with(".local")&&!host.ends_with(".internal")&&!host.ends_with(".home.arpa")
        },
        Some(url::Host::Ipv4(ip))=>public_v4(ip),
        Some(url::Host::Ipv6(ip))=>{
            if let Some(v4)=ip.to_ipv4_mapped(){public_v4(v4)}else{(ip.segments()[0]&0xe000)==0x2000&&!ip.is_loopback()&&!ip.is_unspecified()}
        },
        None=>false,
    }
}
fn public_v4(ip:std::net::Ipv4Addr)->bool{
    let [a,b,_,_]=ip.octets();
    !ip.is_private()&&!ip.is_loopback()&&!ip.is_link_local()&&!ip.is_unspecified()&&!ip.is_broadcast()&&!ip.is_multicast()
        &&a!=0&&a<240&&!(a==100&&(64..=127).contains(&b))&&!(a==198&&(18..=19).contains(&b))
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn static_policy_is_unchanged_and_interactive_still_has_opaque_origin(){
        assert!(!Mode::Safe.csp().contains("allow-scripts"));assert!(Mode::Safe.csp().contains("script-src 'none'"));
        assert!(Mode::Interactive.csp().starts_with("sandbox allow-scripts;"));assert!(!Mode::Interactive.csp().contains("allow-same-origin"));
        for directive in["worker-src 'none'","frame-src 'none'","form-action 'none'","base-uri 'none'"]{assert!(Mode::Interactive.csp().contains(directive));}
        assert_ne!(Mode::Safe.acknowledgement(),Mode::Interactive.acknowledgement());
    }
    #[test]fn networking_is_explicit_and_never_grants_dashboard_file_or_media_capabilities(){
        for mode in[Mode::Safe,Mode::Interactive]{assert!(resource_allowed(mode,44444,DOCUMENT));
            for target in["http://127.0.0.1:44444/api/chat/info","http://alias.example:44444/api/snapshot","http://alias.example:43127/api/snapshot","http://localhost:8080/","http://localhost.:8080/","http://service.local/","http://dashboard/","http://10.0.0.1/","http://192.168.0.1/","http://169.254.169.254/","http://[::1]/","http://[::ffff:127.0.0.1]/","http://2130706433/","file:///C:/Windows/win.ini","javascript:alert(1)"]{assert!(!resource_allowed(mode,44444,target),"{mode:?}: {target}");}}
        assert!(!resource_allowed(Mode::Safe,44444,"https://example.org/script.js"));
        assert!(resource_allowed(Mode::Interactive,44444,"https://example.org/script.js"));
        assert!(resource_allowed(Mode::Interactive,44444,"http://example.org/data"));
    }
}
