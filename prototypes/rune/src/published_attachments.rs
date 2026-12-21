//! Components V2 and forwarded snapshots can carry files while `attachments`
//! is empty. Normalize metadata only; bytes still use the message-scoped backend
//! route, which refreshes signed URLs and verifies attachment membership.
use crate::{client::Attachment,identity::valid_id};
use serde_json::Value;

struct Reference{url:String,id:String,name:String}
fn reference(value:&str)->Option<Reference>{
    let url=url::Url::parse(value).ok()?;
    if url.scheme()!="https"||!url.username().is_empty()||url.password().is_some()||url.port().is_some()
        ||!["cdn.discordapp.com","media.discordapp.net"].contains(&url.host_str()?){return None;}
    let parts=url.path_segments()?.collect::<Vec<_>>();
    if parts.len()!=4||parts[0]!="attachments"||!valid_id(parts[1])||!valid_id(parts[2])||parts[3].is_empty(){return None;}
    let name=percent_encoding::percent_decode_str(parts[3]).decode_utf8().ok()?.into_owned();
    // Match decodeURIComponent's rejection of malformed percent escapes.
    let bytes=parts[3].as_bytes();
    for(i,b)in bytes.iter().enumerate(){if *b==b'%'&&(i+2>=bytes.len()||!bytes[i+1].is_ascii_hexdigit()||!bytes[i+2].is_ascii_hexdigit()){return None;}}
    Some(Reference{url:url.to_string(),id:parts[2].into(),name})
}

pub fn normalize(value:&Value,mut files:Vec<Attachment>)->Vec<Attachment>{
    if let Some(snapshot)=value["message_snapshots"].as_array().filter(|s|s.len()==1).and_then(|s|s.first()){
        for file in snapshot["message"]["attachments"].as_array().into_iter().flatten().take(256){
            if let Ok(file)=serde_json::from_value::<Attachment>(file.clone()){
                if !files.iter().any(|known|known.id==file.id){files.push(file);}
            }
        }
    }
    let mut budget=256;
    for component in value["components"].as_array().into_iter().flatten().take(256){walk(component,&mut files,0,&mut budget);}
    for embed in value["embeds"].as_array().into_iter().flatten().take(32){
        resource(&embed["image"],None,0,&mut files);resource(&embed["thumbnail"],None,0,&mut files);
    }
    files
}
fn resource(value:&Value,name:Option<&str>,size:u64,files:&mut Vec<Attachment>){
    let Some(reference)=["url","proxy_url"].iter().filter_map(|key|value[key].as_str()).find_map(reference)else{return;};
    if value["attachment_id"].as_str().is_some_and(|id|id!=reference.id){return;}
    if let Some(known)=files.iter_mut().find(|file|file.id==reference.id){known.url=Some(reference.url);return;}
    if files.len()>=512{return;}
    let dimension=|key:&str|value[key].as_u64().and_then(|n|u32::try_from(n).ok());
    files.push(Attachment{id:reference.id,filename:name.filter(|n|!n.is_empty()).unwrap_or(&reference.name).into(),size,
        content_type:value["content_type"].as_str().map(str::to_owned),url:Some(reference.url),proxy_url:None,
        width:dimension("width"),height:dimension("height"),duration_secs:None,waveform:None});
}
fn walk(value:&Value,files:&mut Vec<Attachment>,depth:usize,budget:&mut usize){
    if depth>12||*budget==0{return;}*budget-=1;
    match value["type"].as_u64(){
        Some(12)=>for item in value["items"].as_array().into_iter().flatten().take(32){resource(&item["media"],None,0,files);},
        Some(11)=>resource(&value["media"],None,0,files),
        Some(13)=>resource(&value["file"],value["name"].as_str(),value["size"].as_u64().unwrap_or(0),files),
        Some(1|9|17)=>{
            for child in value["components"].as_array().into_iter().flatten().take(256){walk(child,files,depth+1,budget);}
            if value["accessory"].is_object(){walk(&value["accessory"],files,depth+1,budget);}
        },_=>{},
    }
}

#[cfg(test)]mod tests{
    use super::*;use serde_json::json;
    const CHANNEL:&str="1582494155823910944";const FILE:&str="1583342754279334008";
    fn media()->Value{json!({"attachment_id":FILE,"url":format!("https://cdn.discordapp.com/attachments/{CHANNEL}/{FILE}/screen%20shot.png?ex=fixture"),"content_type":"image/png","width":1440,"height":940})}
    #[test]fn filenames_hosts_paths_and_attachment_ids_are_strict(){
        let url=media()["url"].as_str().unwrap().to_owned();assert_eq!(reference(&url).unwrap().name,"screen shot.png");
        assert!(reference(&url.replace("cdn.discordapp.com","media.discordapp.net")).is_some());
        assert!(reference(&url.replace("cdn.discordapp.com","cdn.discordapp.com:443")).is_some());
        for bad in[url.replace("https:","http:"),url.replace("cdn.discordapp.com","evil.example"),url.replace("cdn.discordapp.com","user@cdn.discordapp.com"),url.replace("cdn.discordapp.com","cdn.discordapp.com:444"),url.replace("/attachments/","/external/"),url.replace(FILE,"not-an-id"),url.replace("screen%20shot.png","bad%xy.png"),url.replace("screen%20shot.png","bad%ff.png"),url.replace("screen%20shot.png","nested/screen.png")]{assert!(reference(&bad).is_none());}
        let mut mismatch=media();mismatch["attachment_id"]=json!("1583342754682110164");let mut files=vec![];resource(&mismatch,None,0,&mut files);assert!(files.is_empty());
        let mut no_id=media();no_id.as_object_mut().unwrap().remove("attachment_id");no_id["id"]=json!("999999999999999999");resource(&no_id,None,0,&mut files);assert_eq!(files[0].id,FILE);
    }
    #[test]fn nested_files_accessories_and_embeds_deduplicate_and_keep_known_metadata(){
        let value=json!({"components":[{"type":17,"components":[{"type":13,"name":"renamed.png","size":123,"file":media()}],"accessory":{"type":11,"media":media()}}],"embeds":[{"image":media(),"thumbnail":media()}]});
        let files=normalize(&value,vec![]);assert_eq!(files.len(),1);assert_eq!(files[0].filename,"renamed.png");assert_eq!(files[0].size,123);assert_eq!(files[0].width,Some(1440));
        let mut known=files[0].clone();known.filename="original.png".into();known.size=456;known.duration_secs=Some(2.0);
        let files=normalize(&value,vec![known]);assert_eq!(files.len(),1);assert_eq!(files[0].filename,"original.png");assert_eq!(files[0].size,456);assert_eq!(files[0].duration_secs,Some(2.0));
    }
    #[test]fn forwarded_files_are_preserved_and_untrusted_external_media_is_not_promoted(){
        let value=json!({"message_snapshots":[{"message":{"attachments":[{"id":FILE,"filename":"forwarded.png","size":321,"url":media()["url"]}]}}],"components":[{"type":12,"items":[{"media":media()},{"media":{"url":"https://tracker.example/image.png"}}]}]});
        let files=normalize(&value,vec![]);assert_eq!(files.len(),1);assert_eq!(files[0].filename,"forwarded.png");assert_eq!(files[0].size,321);
    }
    #[test]fn deep_and_wide_trees_remain_bounded(){
        let mut component=json!({"type":11,"media":media()});for _ in 0..14{component=json!({"type":17,"components":[component]});}
        assert!(normalize(&json!({"components":[component]}),vec![]).is_empty());
        let mut components=vec![json!({"type":10,"content":"text"});256];components.push(json!({"type":11,"media":media()}));
        assert!(normalize(&json!({"components":components}),vec![]).is_empty());
    }
}
